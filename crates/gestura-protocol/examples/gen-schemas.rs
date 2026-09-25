//! Writes `schemas/*.schema.json` from the Rust types. Run from anywhere in
//! the repo:
//!
//! ```text
//! cargo run -p gestura-protocol --features schema --example gen-schemas
//! ```
//!
//! `tests/schemas_up_to_date.rs` fails if the checked-in files differ from
//! what this would write.

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let dir = root.join("schemas");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, json) in gestura_protocol::schemas::all() {
        std::fs::write(dir.join(format!("{name}.schema.json")), json).unwrap();
        println!("wrote schemas/{name}.schema.json");
    }
}
