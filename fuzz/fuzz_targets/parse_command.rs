//! Fuzzes the `ledger` input parser with arbitrary bytes.
//!
//! Properties: parsing never panics, and a parsed command renders to a line that parses back to
//! the same command.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let line = String::from_utf8_lossy(data);
    if let Ok(command) = cli::parse_command(&line) {
        let rendered = cli::render_command(command);
        assert_eq!(cli::parse_command(&rendered), Ok(command), "round trip failed for {line:?}");
    }
});
