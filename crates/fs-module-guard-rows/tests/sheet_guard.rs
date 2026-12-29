//! Rows of the guard sheet on the object host: the ten kinds register, none has a trash or a versions set (nothing reaches them with an undo), and
//! the rows that H3 and H4 must turn green are named here as ignored rows with the reason (red by design until their head).

#![cfg(unix)]

use std::path::PathBuf;

use fs_object_kit::Rig;

const T0: i64 = 1_794_823_200_000;
const KINDS: [&str; 10] = [
    "device-key",
    "invitation",
    "release",
    "call",
    "consent",
    "guard-mode",
    "guard-log",
    "challenge",
    "security-list-entry",
    "frozen-repository",
];

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The stand-in base sheet of the actor kinds (the guard sheet references `Actor`; the real base sheet has no repo yet).
fn bases() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/base_actors")
}

fn rig() -> (tokio::runtime::Runtime, Rig) {
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let rig = runtime
        .block_on(Rig::open_with(
            &folder(),
            &[bases().as_path()],
            1_000_000,
            T0,
        ))
        .expect("the guard sheet loads and registers on the host");
    (runtime, rig)
}

#[test]
fn guard_sheet_registers_with_its_ten_kinds() {
    let (_runtime, rig) = rig();
    let kinds: Vec<&str> = rig.sheet.kinds.iter().map(|k| k.key.as_str()).collect();
    for wanted in KINDS {
        assert!(
            kinds.contains(&wanted),
            "kind {wanted} missing in {kinds:?}"
        );
    }
    assert_eq!(kinds.len(), KINDS.len());
}

#[test]
fn guard_no_kind_has_a_trash_or_a_versions_set() {
    let (_runtime, rig) = rig();
    for kind in &rig.sheet.kinds {
        let sets = format!("{:?}", kind.sets);
        assert!(
            !sets.contains("trash") && !sets.contains("versions"),
            "kind {} offers {sets}",
            kind.key
        );
    }
}

#[test]
#[ignore = "H3: the state words (invite, release, revoke, stop, reopen, decide) with the device proof"]
fn guard_a_bot_or_ai_never_writes_a_guard_kind() {}

#[test]
#[ignore = "H3: guard-mode absent or unreadable reads as stopped (the native decides); one-unit write of a settled call, its proof and its release"]
fn guard_a_missing_mode_reads_as_stopped() {}

#[test]
#[ignore = "H3: guard-log, call and consent are append-only for words; the purge by the forgetting periods (Q35) still removes them"]
fn guard_log_is_append_only_but_purged_by_the_forgetting_periods() {}

#[test]
#[ignore = "H4: the guard reads messages' call records as a declared read of another module and never a message body"]
fn guard_reads_no_message_body() {}

#[test]
#[ignore = "H4: AiGate cannot reach the guard (door down, not installed, unreadable refusal): the AI call is refused with a stable code"]
fn guard_unreachable_refuses_the_ai_call_with_a_stable_code() {}

const WORDS: [&str; 10] = [
    "guard.invite",
    "guard.uninvite",
    "guard.release",
    "guard.revoke",
    "guard.revoke-program",
    "guard.stop",
    "guard.reopen",
    "guard.decide",
    "guard.enrol",
    "guard.remove-device",
];

#[test]
fn guard_every_word_that_changes_the_state_is_a_human_only_write_and_nothing_else_is_declared() {
    let (_runtime, rig) = rig();
    let found: Vec<&str> = rig
        .sheet
        .commands
        .iter()
        .map(|c| c.capability.as_str())
        .collect();
    assert_eq!(found, WORDS, "the declared words");
    for command in &rig.sheet.commands {
        assert!(
            command.human_only,
            "{} must be human-only",
            command.capability
        );
        assert_eq!(
            format!("{:?}", command.access),
            "Write",
            "{} writes",
            command.capability
        );
    }
}
