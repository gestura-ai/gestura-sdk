# Manifest registry

Known intent-target manifests, keyed by what a BLE node's `ManifestRef`
characteristic reports: `(target_id, manifest_version, sha256)` — see
`docs/ssp-v0.4-intent-layer.md` §8 (decision §10.4). A host that reads a
`ManifestRef` looks the hash up here (or in its own cache) before falling back
to the chunked GATT read, so a first connect to a known node costs one ATT
read instead of a manifest walk.

- `index.json` — `[{ target_id, manifest_version, sha256, size, path }]`.
  `sha256` is over the manifest's canonical JSON (`Manifest::canonical_json`,
  compact `serde_json`), lowercase hex; `size` is that JSON's byte length.
- `manifests/<target_id with ':' → '.'>.json` — the full `Manifest` value,
  pretty-printed for humans (the hash is of the compact form, not this file).

Both are generated from `gestura_protocol::samples` by
`cargo run -p gestura-protocol --features hash --example gen-vectors`; the
crate's conformance tests check the index against the manifests. Adding a
real target means adding its manifest builder to `samples.rs` (or, once
targets ship their own, dropping the manifest here and adding an index entry
produced by `ManifestRef::for_manifest`).

Entries today: `vehicle:nova-1964` (the '64 Nova car node, the reference
vehicle target) and `app:gestura.assistant` (Gestura.app's push-to-talk /
stop — the first in-process target per decision §10.5).
