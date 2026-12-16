# The ledger HTTP service. Both bases are pinned by digest, so a rebuild uses the same bytes; bump
# them in their own PR (docs/upgrade-cadence.md). Build: docker build -t ledger-http .
FROM rust:1.100.1-slim-bookworm@sha256:e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc AS build
WORKDIR /src
# The image's own toolchain is the pinned one; naming it skips the clippy and rustfmt components
# rust-toolchain.toml asks for, which a release build doesn't use. SQLX_OFFLINE makes the query
# macros read .sqlx/ instead of a database.
ENV RUSTUP_TOOLCHAIN=1.100.1 SQLX_OFFLINE=true CARGO_INCREMENTAL=0
COPY . .
RUN cargo build --release --locked --package http-api --bin ledger-http

# distroless/cc: glibc and libgcc only, no shell or package manager, and the same Debian release
# as the build image so the binary's glibc matches.
FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /src/target/release/ledger-http /usr/local/bin/ledger-http
USER nonroot:nonroot
EXPOSE 8080
ENV LEDGER_LISTEN=0.0.0.0:8080
ENTRYPOINT ["/usr/local/bin/ledger-http"]
CMD ["serve"]
