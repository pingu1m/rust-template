use std::fs;
use std::path::Path;

use http_api::api::openapi_json;

/// The committed contract the TypeScript template generates its types from.
const CONTRACT: &str = "../../contracts/api/ledger.openapi.json";

#[test]
fn the_committed_contract_is_the_generated_document() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(CONTRACT);
    let committed = fs::read_to_string(path).expect("the contract file exists");
    assert!(
        committed == openapi_json(),
        "contracts/api/ledger.openapi.json is stale: regenerate it with \
         `cargo run -p http-api -- openapi > contracts/api/ledger.openapi.json`, and change it \
         only with the owner's review (it is the contract the Python and TypeScript templates share)"
    );
}
