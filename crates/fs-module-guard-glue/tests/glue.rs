//! Rows of the glue on the real object host: the person is the door's stamp, a word is one unit, a replay is refused, and a state that moved
//! is refused as a whole.
//!
//! Pattern: Rig over the guard sheet (the kit's host with the module registered) and a stand-in actor map.

#![cfg(unix)]

mod glue_support;

use fs_core_contract::Acting;
use fs_module_guard_glue::{Entropy, Guard, OsEntropy};
use fs_module_guard_natives::call_message;
use fs_object_kit::door::{call, me};
use glue_support::*;

#[tokio::test]
async fn an_invite_over_an_issued_challenge_writes_the_invitation_and_the_log_consumes_the_challenge_and_a_replay_is_refused()
 {
    let (rig, map, _who) = ready().await;
    let (human, seat) = (me(8), call(3, Acting::Machine, None, true));
    let challenge = issue(&rig, &map, &human, &seat, T0 + 5).await;
    let args = [("participant", "seat-1")];
    let signature = call_message(GUARD, "guard.invite", &args, &challenge);
    let w = word("guard.invite", &args, &challenge, &signature);
    assert_eq!(
        run(&rig, &map, &human, &seat, &w, T0 + 10).await,
        Ok("invited")
    );
    // The log holds the issue of the challenge and the invite.
    for (kind, n) in [("Invitation", 1), ("Challenge", 1), ("GuardLog", 2)] {
        assert_eq!(count(&rig, kind, &seat).await, n, "{kind}");
    }
    // The same signed call again: its challenge is consumed.
    assert_eq!(
        run(&rig, &map, &human, &seat, &w, T0 + 11).await,
        Err("guard-challenge-used".to_owned())
    );
    assert_eq!(count(&rig, "Invitation", &seat).await, 1);
}

#[tokio::test]
async fn a_challenge_that_was_never_issued_or_has_expired_or_belongs_to_another_guard_is_refused() {
    let (rig, map, _who) = ready().await;
    let (human, seat) = (me(8), call(3, Acting::Machine, None, true));
    let args = [("participant", "seat-1")];
    // Never issued: a value of the caller's own choosing.
    let own = vec![9_u8; 16];
    let signed = call_message(GUARD, "guard.invite", &args, &own);
    let unissued = word("guard.invite", &args, &own, &signed);
    assert_eq!(
        run(&rig, &map, &human, &seat, &unissued, T0 + 10).await,
        Err("guard-challenge-unknown".to_owned())
    );
    // Issued, then used long after its expiry.
    let challenge = issue(&rig, &map, &human, &seat, T0 + 5).await;
    let signature = call_message(GUARD, "guard.invite", &args, &challenge);
    let w = word("guard.invite", &args, &challenge, &signature);
    assert_eq!(
        run(&rig, &map, &human, &seat, &w, T0 + 5 + 300_001).await,
        Err("guard-challenge-expired".to_owned())
    );
    // A signature that names another guard is good nowhere here.
    let elsewhere = call_message("guard-host-2", "guard.invite", &args, &challenge);
    let foreign = word("guard.invite", &args, &challenge, &elsewhere);
    assert_eq!(
        run(&rig, &map, &human, &seat, &foreign, T0 + 10).await,
        Err("guard-proof-missing".to_owned())
    );
    assert_eq!(count(&rig, "Invitation", &seat).await, 0);
}

#[tokio::test]
async fn a_call_that_is_no_persons_hand_a_seat_of_another_person_and_a_bad_signature_write_nothing()
{
    let (rig, map, _who) = ready().await;
    let seat = call(3, Acting::Machine, None, true);
    let human = me(8);
    let challenge = issue(&rig, &map, &human, &seat, T0 + 5).await;
    let args = [("participant", "seat-1")];
    let good = call_message(GUARD, "guard.invite", &args, &challenge);
    let w = word("guard.invite", &args, &challenge, &good);
    // An AI seat is no person's own hand.
    let ai = call(4, Acting::Ai, None, true);
    assert_eq!(
        run(&rig, &map, &ai, &seat, &w, T0 + 10).await,
        Err("guard-not-person".to_owned())
    );
    // The seat acts for person 8; the call of person 7 names another person.
    assert_eq!(
        run(&rig, &map, &me(7), &seat, &w, T0 + 10).await,
        Err("guard-seat-mismatch".to_owned())
    );
    // A signature over another word proves nothing.
    let forged = call_message(GUARD, "guard.uninvite", &args, &challenge);
    let bad = word("guard.invite", &args, &challenge, &forged);
    assert_eq!(
        run(&rig, &map, &human, &seat, &bad, T0 + 10).await,
        Err("guard-proof-missing".to_owned())
    );
    // Only the issue of the challenge is on the log: the refused words wrote nothing.
    assert_eq!(count(&rig, "Invitation", &seat).await, 0);
    assert_eq!(count(&rig, "GuardLog", &seat).await, 1);
}

#[test]
fn the_operating_system_source_gives_fresh_bytes_every_time() {
    let (a, b) = (OsEntropy.bytes(16).unwrap(), OsEntropy.bytes(16).unwrap());
    assert_eq!((a.len(), b.len()), (16, 16));
    assert_ne!(a, b, "two challenges never repeat");
    assert_ne!(a, vec![0_u8; 16]);
    // The fixed source of the other rows is not what a running guard uses.
    assert_ne!(COUNTER.bytes(16), COUNTER.bytes(16));
    assert!(Broken.bytes(16).is_none());
}

#[tokio::test]
async fn a_seat_can_be_invited_again_after_the_invitation_ended_any_number_of_times() {
    let (rig, map, _who) = ready().await;
    let (human, seat) = (me(8), call(3, Acting::Machine, None, true));
    let args = [("participant", "seat-1")];
    for (round, name) in [
        "guard.invite",
        "guard.uninvite",
        "guard.invite",
        "guard.uninvite",
        "guard.invite",
    ]
    .into_iter()
    .enumerate()
    {
        let now = T0 + 10 + i64::try_from(round).unwrap();
        let challenge = issue(&rig, &map, &human, &seat, now).await;
        let signature = call_message(GUARD, name, &args, &challenge);
        let w = word(name, &args, &challenge, &signature);
        assert!(
            run(&rig, &map, &human, &seat, &w, now).await.is_ok(),
            "{name} round {round}"
        );
    }
    // Two ended invitations with distinct tags and one active.
    assert_eq!(count(&rig, "Invitation", &seat).await, 3);
}

#[tokio::test]
async fn a_failing_source_of_random_bytes_issues_no_challenge() {
    let (rig, map, _who) = ready().await;
    let (human, seat) = (me(8), call(3, Acting::Machine, None, true));
    let broken = Guard {
        host: &rig.host,
        key: &rig.key,
        check: &Fake,
        actors: &map,
        guard_id: GUARD,
        entropy: &Broken,
    };
    let refused = broken
        .issue_challenge(&human, &seat, &seat.write().unwrap(), T0 + 5)
        .await;
    assert_eq!(refused.unwrap_err().code(), "guard-entropy-failed");
    assert_eq!(count(&rig, "Challenge", &seat).await, 0);
}
