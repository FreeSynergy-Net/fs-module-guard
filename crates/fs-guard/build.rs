//! Finds the checkout of the `fs-message` (a git dependency) for the tests that read its
//! sources, and exports its directory as `CORE_DIR`. Keeps the tests that read the core sources working.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .output()
        .expect("cargo metadata");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("metadata json");
    let manifest = json["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "fs-message"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("fs-message in metadata");
    // Windows: backslashes, and they would be escapes in the TOML the structure test writes; use slashes.
    let dir = std::path::Path::new(manifest)
        .parent()
        .expect("manifest dir")
        .to_string_lossy()
        .replace('\\', "/");
    println!("cargo:rustc-env=CORE_DIR={dir}");
}
