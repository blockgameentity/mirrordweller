//! Versioned one-time migrations, keyed in `Partition::Meta`.
//!
//! ⛔ Published versions are append-only — never edit, reorder or remove an entry.

use crate::migration::Migration;

pub fn migrations() -> Vec<Migration> {
    Vec::new()
}
