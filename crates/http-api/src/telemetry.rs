//! Telemetry, in the shell only: OTLP traces and metrics, and JSON logs with the trace id.
//!
//! Nothing is exported unless `OTEL_EXPORTER_OTLP_ENDPOINT` is set. [`init`] then installs
//! OpenTelemetry tracer and meter providers with OTLP/HTTP exporters (sending to the endpoint's
//! `/v1/traces` and `/v1/metrics`, and reading the other `OTEL_*` variables themselves) and a
//! `tracing` subscriber that writes JSON lines at `INFO` and above to stdout and turns spans into
//! OTLP spans. Without it, no subscriber and no provider is installed,
//! so every span, count and log line is a no-op and the gate and tests need no collector. The core
//! is never instrumented: `xtask/layers.toml` forbids `tracing` and `opentelemetry` there.
//!
//! Every command records one span, one count on `ledger.commands` and, unless it was accepted, one
//! log line, all keyed by `error.type`: the core's stable error code (`docs/operations.md`).

use std::io;

use app::{EventStore, HandleError, handle};
use domain::{Command, CommandKind, Event};
use opentelemetry::metrics::Counter;
use opentelemetry::trace::{TraceContextExt, TracerProvider as _};
use opentelemetry::{KeyValue, global};
use opentelemetry_otlp::{MetricExporter, SpanExporter, WithExportConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing::Span;
use tracing::field::Empty;
use tracing_opentelemetry::OpenTelemetrySpanExt;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{Layer, Registry};

/// OpenTelemetry's standard variable; telemetry is exported only when it is set.
pub const ENDPOINT_VARIABLE: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";

/// The tracer and meter name, and the default `service.name`.
const INSTRUMENTATION: &str = "ledger";

/// The installed providers; dropping this without [`Telemetry::shutdown`] may lose the last batch.
#[derive(Debug)]
pub struct Telemetry {
    tracer_provider: SdkTracerProvider,
    meter_provider: SdkMeterProvider,
}

impl Telemetry {
    /// Flushes and stops the exporters.
    ///
    /// # Errors
    ///
    /// Returns the exporters' error messages when a flush fails.
    pub fn shutdown(self) -> Result<(), String> {
        let traces = self.tracer_provider.shutdown().map_err(|e| e.to_string());
        let metrics = self.meter_provider.shutdown().map_err(|e| e.to_string());
        traces.and(metrics)
    }
}

/// Installs OTLP exporters and JSON logs when `endpoint` is set; returns `None` otherwise.
///
/// # Errors
///
/// Returns why an exporter or the global subscriber could not be installed.
pub fn init(endpoint: Option<&str>) -> Result<Option<Telemetry>, String> {
    if endpoint.is_none_or(str::is_empty) {
        return Ok(None);
    }
    let resource = Resource::builder()
        .with_service_name(INSTRUMENTATION)
        .build();
    let base = endpoint.unwrap_or_default().trim_end_matches('/');
    let spans = SpanExporter::builder()
        .with_http()
        .with_endpoint(format!("{base}/v1/traces"))
        .build()
        .map_err(|e| format!("span exporter: {e}"))?;
    let tracer_provider = SdkTracerProvider::builder()
        .with_resource(resource.clone())
        .with_batch_exporter(spans)
        .build();
    let metrics = MetricExporter::builder()
        .with_http()
        .with_endpoint(format!("{base}/v1/metrics"))
        .build()
        .map_err(|e| format!("metric exporter: {e}"))?;
    let meter_provider = SdkMeterProvider::builder()
        .with_resource(resource)
        .with_periodic_exporter(metrics)
        .build();
    global::set_meter_provider(meter_provider.clone());
    let tracer = tracer_provider.tracer(INSTRUMENTATION);
    let subscriber = Registry::default().with(json_logs(io::stdout)).with(
        tracing_opentelemetry::layer()
            .with_tracer(tracer)
            .with_filter(LevelFilter::INFO),
    );
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|e| format!("tracing subscriber: {e}"))?;
    Ok(Some(Telemetry {
        tracer_provider,
        meter_provider,
    }))
}

/// One JSON object per log line on `writer`, with the event's fields at the top level.
pub fn json_logs<S, W>(writer: W) -> impl Layer<S>
where
    S: tracing::Subscriber + for<'span> tracing_subscriber::registry::LookupSpan<'span>,
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    tracing_subscriber::fmt::layer()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_span_list(false)
        .with_writer(writer)
        .with_filter(LevelFilter::INFO)
}

/// The command's name in the HTTP API and in telemetry attributes.
#[must_use]
pub const fn command_name(kind: CommandKind) -> &'static str {
    match kind {
        CommandKind::Open => "open",
        CommandKind::Deposit(_) => "deposit",
        CommandKind::Withdraw(_) => "withdraw",
        CommandKind::Close => "close",
    }
}

/// Whether a command was accepted, rejected by the core, or failed in the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The core accepted it (or it was a safe retry).
    Accepted,
    /// The core refused it; `error.type` is the core's code.
    Rejected,
    /// The shell failed: a conflict, a corrupt or unreadable history, or the store is down.
    Failed,
}

impl Outcome {
    /// The outcome's name in telemetry attributes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
        }
    }

    /// The OpenTelemetry span status to set: an error only when the shell failed, because a
    /// rejection is a correct answer.
    #[must_use]
    pub const fn span_status(self) -> Option<&'static str> {
        match self {
            Self::Failed => Some("ERROR"),
            Self::Accepted | Self::Rejected => None,
        }
    }
}

/// The outcome and the `error.type`, if any, of one handled command.
#[must_use]
pub const fn classify(result: &Result<Vec<Event>, HandleError>) -> (Outcome, Option<&'static str>) {
    match result {
        Ok(_) => (Outcome::Accepted, None),
        Err(error @ HandleError::Rejected(_)) => (Outcome::Rejected, Some(error.code())),
        Err(error @ (HandleError::Corrupt(_) | HandleError::Store(_))) => {
            (Outcome::Failed, Some(error.code()))
        }
    }
}

/// Handles one command with `app::handle` and records its span, count and log line.
///
/// # Errors
///
/// Returns what `app::handle` returns: the core's refusal or the shell's failure.
pub fn handle_recorded(
    store: &mut impl EventStore,
    stream_id: &str,
    command: Command,
) -> Result<Vec<Event>, HandleError> {
    let name = command_name(command.kind);
    let span = tracing::info_span!(
        "ledger.command",
        ledger.command = name,
        ledger.stream_id = stream_id,
        error.type = Empty,
        otel.status_code = Empty,
    );
    let _entered = span.enter();
    let result = handle(store, command);
    let (outcome, error_type) = classify(&result);
    let mut attributes = vec![
        KeyValue::new("command", name),
        KeyValue::new("outcome", outcome.name()),
    ];
    if let Some(code) = error_type {
        attributes.push(KeyValue::new("error.type", code));
        span.record("error.type", code);
        let trace_id = Span::current().context().span().span_context().trace_id();
        tracing::info!(
            code,
            command = name,
            stream_id,
            trace_id = %trace_id,
            "command {}",
            outcome.name()
        );
    }
    if let Some(status) = outcome.span_status() {
        span.record("otel.status_code", status);
    }
    commands_counter().add(1, &attributes);
    result
}

/// The `ledger.commands` counter on the global meter: a no-op unless [`init`] installed one.
fn commands_counter() -> Counter<u64> {
    global::meter(INSTRUMENTATION)
        .u64_counter("ledger.commands")
        .with_unit("{command}")
        .with_description("Commands handled, by outcome.")
        .build()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use app::{HandleError, InMemoryStore, StoreError};
    use domain::{Amount, Command, CommandId, CommandKind};
    use tracing_subscriber::Registry;
    use tracing_subscriber::fmt::MakeWriter;
    use tracing_subscriber::layer::SubscriberExt;

    use super::{Outcome, classify, handle_recorded, init, json_logs};

    /// A writer that keeps every line in memory.
    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Lines {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .expect("not poisoned")
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'writer> MakeWriter<'writer> for Lines {
        type Writer = Self;

        fn make_writer(&'writer self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn outcomes_have_stable_names_and_only_failures_are_span_errors() {
        let all = [Outcome::Accepted, Outcome::Rejected, Outcome::Failed];
        let names: Vec<_> = all.iter().map(|outcome| outcome.name()).collect();
        assert_eq!(names, ["accepted", "rejected", "failed"]);
        let statuses: Vec<_> = all.iter().map(|outcome| outcome.span_status()).collect();
        assert_eq!(statuses, [None, None, Some("ERROR")]);
    }

    #[test]
    fn a_shell_failure_is_failed_with_the_shell_code() {
        let conflict = Err(HandleError::Store(StoreError::Conflict {
            expected: 0,
            actual: 1,
        }));
        assert_eq!(classify(&conflict), (Outcome::Failed, Some("conflict")));
        assert_eq!(classify(&Ok(Vec::new())), (Outcome::Accepted, None));
    }

    #[test]
    fn with_an_endpoint_the_exporters_install_and_report_a_failed_flush() {
        // Port 9 (discard) has no collector, so flushing the recorded span must fail.
        let telemetry = init(Some("http://127.0.0.1:9"))
            .expect("the exporters build")
            .expect("an endpoint installs telemetry");
        let mut store = InMemoryStore::default();
        let open = Command {
            id: CommandId::new(1),
            kind: CommandKind::Open,
        };
        handle_recorded(&mut store, "account-1", open).expect("open is accepted");
        assert!(telemetry.shutdown().is_err());
    }

    #[test]
    fn without_an_endpoint_nothing_is_installed() {
        assert!(matches!(init(None), Ok(None)));
        assert!(matches!(init(Some("")), Ok(None)));
    }

    #[test]
    fn a_rejected_command_logs_one_json_line_with_the_core_code() {
        let lines = Lines::default();
        let subscriber = Registry::default().with(json_logs(lines.clone()));
        let mut store = InMemoryStore::default();
        let withdraw = Command {
            id: CommandId::new(1),
            kind: CommandKind::Withdraw(Amount::new(5)),
        };
        let result = tracing::subscriber::with_default(subscriber, || {
            handle_recorded(&mut store, "account-1", withdraw)
        });
        assert_eq!(classify(&result), (Outcome::Rejected, Some("not-open")));
        let text = String::from_utf8(lines.0.lock().expect("not poisoned").clone()).expect("UTF-8");
        let logged: serde_json::Value = serde_json::from_str(text.trim()).expect("one JSON line");
        assert_eq!(logged["code"], "not-open");
        assert_eq!(logged["command"], "withdraw");
        assert_eq!(logged["stream_id"], "account-1");
        assert!(logged["trace_id"].is_string(), "{logged}");
    }
}
