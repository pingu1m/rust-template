//! Integration tests for the Postgres store: one test binary per crate, to keep link times short.
//!
//! - `postgres`: the store laws, the concurrency simulation and the projection read rule, against
//!   a real database. Ignored unless run with `--run-ignored only` and `DATABASE_URL` set (the
//!   `store-integration` CI job).

#![expect(clippy::expect_used, reason = "test helpers state expectations")]

mod postgres;
