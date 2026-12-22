//! What is true by structure, checked with a real compiler against the public face of this crate:
//! nobody outside can build the guard's capabilities, a gate has no way to the guard's state, and a
//! gate takes no risk from its caller. (That the module's own traits give a provider no way into the
//! guard or the store is a row of fs-module-message, see CHECKLIST "rows moved".)

use std::path::Path;
use std::process::{Command, Output};

fn check(dir: &Path, target: &Path, code: &str) -> Output {
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("lib.rs"), code).unwrap();
    Command::new(env!("CARGO"))
        .args(["check", "--offline", "-j", "4"])
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", target)
        .output()
        .unwrap()
}

#[test]
fn nobody_outside_can_build_the_capabilities_or_reach_a_guard_from_a_gate() {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dir = tmp.join("structure-crate");
    std::fs::create_dir_all(&dir).unwrap();
    let guard_dir = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let guard = guard_dir.as_str();
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"structure\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
             [dependencies]\nfs-guard = {{ path = \"{guard}\" }}\n\
             fs-module-message-contract = {{ version = \"0.2\", registry = \"freesynergy\" }}\n\n\
             [workspace]\n"
        ),
    )
    .unwrap();
    std::fs::copy(
        Path::new(guard).join("../../Cargo.lock"),
        dir.join("Cargo.lock"),
    )
    .unwrap();
    // The registry named by the workspace's own cargo config.
    std::fs::create_dir_all(dir.join(".cargo")).unwrap();
    std::fs::copy(
        Path::new(guard).join("../../.cargo/config.toml"),
        dir.join(".cargo/config.toml"),
    )
    .unwrap();
    let target = tmp.join("structure-target");

    let fine = check(
        &dir,
        &target,
        "pub fn f(g: &dyn fs_guard::Gate) -> &dyn fs_guard::Gate { g }\n",
    );
    assert!(
        fine.status.success(),
        "the harness itself is broken: {}",
        String::from_utf8_lossy(&fine.stderr)
    );
    for (code, why, expected) in [
        (
            "pub fn f(e: std::sync::Arc<fs_guard::GuardEngine>) { let _ = fs_guard::LocalEnrolment::new(e); }\n",
            "`LocalEnrolment` must come only from `open`",
            "error[E0624]",
        ),
        (
            "pub fn f() { let _ = fs_guard::GuardEngine { me: std::sync::Weak::new() }; }\n",
            "`GuardEngine` must not be built from outside",
            "cannot construct `GuardEngine` with struct literal syntax due to private field",
        ),
        (
            "pub async fn f(g: &dyn fs_guard::Gate) { let _ = g.state().await; }\n",
            "a `Gate` must have no `Guard` method",
            "error[E0599]",
        ),
        (
            "use fs_guard::Gate;\npub async fn f(g: &dyn Gate, c: &fs_guard::Caller, a: &fs_guard::Arguments) { let _ = g.check(c, \"x\", a, fs_module_message_contract::ToolCallRisk::ReadsOnly).await; }\n",
            "`check` must take no risk from a caller",
            "error[E0061]",
        ),
    ] {
        let refused = check(&dir, &target, code);
        assert!(!refused.status.success(), "{why}");
        let errors = String::from_utf8_lossy(&refused.stderr);
        assert!(
            errors.contains(expected),
            "{why}: failed for another reason than {expected}: {errors}"
        );
    }
}
