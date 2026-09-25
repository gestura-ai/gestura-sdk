//! Writes the v0.4 golden conformance vectors and the registry's first
//! entries from `gestura_protocol::samples`. Run from anywhere in the repo:
//!
//! ```text
//! cargo run -p gestura-protocol --features hash --example gen-vectors
//! ```
//!
//! `tests/conformance_v04.rs` fails if the checked-in files differ from what
//! this would write.

use gestura_protocol::intent::ManifestRef;
use gestura_protocol::samples;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn pretty<T: serde::Serialize>(value: &T) -> String {
    let mut json = serde_json::to_string_pretty(value).expect("serializes");
    json.push('\n');
    json
}

fn main() {
    let root = repo_root();
    let vectors = root.join("conformance/v0.4");
    std::fs::create_dir_all(&vectors).unwrap();
    for (name, json) in gestura_protocol::samples::conformance_vectors() {
        std::fs::write(vectors.join(format!("{name}.json")), json).unwrap();
        println!("wrote conformance/v0.4/{name}.json");
    }

    let manifests = root.join("registry/manifests");
    std::fs::create_dir_all(&manifests).unwrap();
    let mut index = Vec::new();
    for manifest in [samples::nova_manifest(), samples::assistant_manifest()] {
        let reference = ManifestRef::for_manifest(&manifest);
        let file = format!("{}.json", manifest.target_id.replace(':', "."));
        std::fs::write(manifests.join(&file), pretty(&manifest)).unwrap();
        println!("wrote registry/manifests/{file}");
        index.push(serde_json::json!({
            "target_id": reference.target_id,
            "manifest_version": reference.manifest_version,
            "sha256": reference.sha256,
            "size": reference.size,
            "path": format!("manifests/{file}"),
        }));
    }
    std::fs::write(root.join("registry/index.json"), pretty(&index)).unwrap();
    println!("wrote registry/index.json");
}
