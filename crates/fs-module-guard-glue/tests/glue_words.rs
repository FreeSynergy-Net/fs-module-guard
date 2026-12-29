//! The row that sends every word which writes a read-only column through the real host.
//!
//! Pattern: Table of rows.

#![cfg(unix)]

mod glue_support;

use fs_core_contract::Acting;
use fs_module_guard_natives::call_message;
use fs_object_kit::door::{call, me};
use glue_support::*;

#[tokio::test]
async fn every_word_that_writes_a_word_written_column_is_accepted_by_the_host() {
    let (rig, map, _who) = ready().await;
    let (human, seat) = (me(8), call(3, Acting::Machine, None, true));
    let key_b = "b".repeat(64);
    let release = [
        ("participant", "seat-1"),
        ("program", "notes"),
        ("risk", "reads-only"),
    ];
    let steps: Vec<(&str, Vec<(&str, &str)>)> = vec![
        // No mode record means stopped (the safe default): the first word opens the guard, the later stop and reopen end and reuse that record.
        ("guard.reopen", vec![]),
        ("guard.invite", vec![("participant", "seat-1")]),
        ("guard.release", release.to_vec()),
        ("guard.revoke", release.to_vec()),
        ("guard.enrol", vec![("publicKey", key_b.as_str())]),
        ("guard.remove-device", vec![("publicKey", key_b.as_str())]),
        ("guard.stop", vec![]),
        ("guard.reopen", vec![]),
        ("guard.uninvite", vec![("participant", "seat-1")]),
    ];
    for (round, (name, args)) in steps.iter().enumerate() {
        let now = T0 + 10 + i64::try_from(round).unwrap();
        let challenge = issue(&rig, &map, &human, &seat, now).await;
        let signature = call_message(GUARD, name, args, &challenge);
        let w = word(name, args, &challenge, &signature);
        let answer = run(&rig, &map, &human, &seat, &w, now).await;
        assert!(
            answer.is_ok(),
            "{name} (round {round}) is accepted, got {answer:?}"
        );
    }
    // ended-at on an invitation, a release and a device key, and the mode record, were all written by the words.
    assert_eq!(count(&rig, "Invitation", &seat).await, 1);
    assert_eq!(count(&rig, "Release", &seat).await, 1);
    assert_eq!(count(&rig, "DeviceKey", &seat).await, 2);
    assert_eq!(count(&rig, "GuardMode", &seat).await, 1);
}
