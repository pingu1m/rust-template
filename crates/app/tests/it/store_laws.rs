//! The store laws (`store_laws::check_laws`) against the in-memory store, in the gate.

use app::InMemoryStore;

#[test]
fn the_in_memory_store_obeys_the_store_laws() {
    assert_eq!(store_laws::check_laws(InMemoryStore::default), Ok(()));
}
