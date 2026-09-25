//! `schemas/*.schema.json` must match what the crate generates.

use std::path::PathBuf;

#[test]
fn checked_in_schemas_match_the_types() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let expected = gestura_protocol::schemas::all();
    for (name, json) in &expected {
        let path = dir.join(format!("{name}.schema.json"));
        // LF-normalised: a Windows checkout with autocrlf rewrites the files.
        let on_disk = std::fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n")).unwrap_or_else(|e| {
            panic!("{}: {e} — run `cargo run -p gestura-protocol --features schema --example gen-schemas`", path.display())
        });
        assert_eq!(
            &on_disk,
            json,
            "{} is stale — regenerate with gen-schemas",
            path.display()
        );
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(
            parsed["$schema"], "https://json-schema.org/draft/2020-12/schema",
            "{name}"
        );
    }
    let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .trim_end_matches(".schema.json")
                .to_string()
        })
        .collect();
    on_disk.sort();
    let mut known: Vec<String> = expected.iter().map(|(n, _)| n.to_string()).collect();
    known.sort();
    assert_eq!(on_disk, known);
}
