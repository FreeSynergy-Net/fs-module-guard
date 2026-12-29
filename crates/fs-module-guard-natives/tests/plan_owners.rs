//! Rows of the decisions that belong to one person, the mode of the guard and the decision on a waiting call.
//!
//! Pattern: Table of rows.

mod plan_support;

use fs_module_guard_natives::*;
use plan_support::*;

#[test]
fn a_plan_acts_for_the_person_of_the_proof_and_for_nobody_else() {
    let s = state();
    for (who, person) in [(A, ALICE), (B, BOB)] {
        let made = creates(&inv(&s, who, "seat-1").unwrap());
        assert!(made[0].1.contains(&("by", person.to_owned())), "{made:?}");
    }
}

#[test]
fn nobody_ends_or_extends_what_another_person_decided() {
    let mut s = state();
    s.invitations.push(invited("seat-1", ALICE, None));
    s.releases = vec![
        released("seat-1", "notes", "reads-only", ALICE, None),
        released("seat-1", "mail", "reads-only", BOB, None),
    ];
    assert_eq!(uninv(&s, B, "seat-1").unwrap_err(), WordFault::NotYours);
    assert_eq!(
        rel(&s, B, ("seat-1", "files", "reads-only")).unwrap_err(),
        WordFault::NotYours
    );
    assert_eq!(
        rev(&s, B, ("seat-1", "notes", "reads-only")).unwrap_err(),
        WordFault::NotYours
    );
    assert!(rev(&s, B, ("seat-1", "mail", "reads-only")).is_ok());
    assert_eq!(revprog(&s, A, "mail").unwrap_err(), WordFault::NotReleased);
    assert!(revprog(&s, B, "mail").is_ok());
    assert_eq!(revprog(&s, B, "notes").unwrap_err(), WordFault::NotReleased);
}

#[test]
fn stop_and_reopen_change_the_mode_once_and_say_so_when_it_is_already_so() {
    let open = state();
    let stopped = Snapshot {
        mode: Mode::Stopped,
        ..state()
    };
    assert_eq!(
        mode(&open, A, Mode::Stopped).unwrap().writes[1],
        Write::SetMode(Mode::Stopped, ALICE.to_owned())
    );
    assert_eq!(
        mode(&open, A, Mode::Open).unwrap_err(),
        WordFault::ModeUnchanged
    );
    assert_eq!(
        mode(&stopped, A, Mode::Open).unwrap().event,
        "reopened-without-stopper"
    );
}

#[test]
fn only_the_person_who_stopped_the_guard_reopens_it() {
    let stopped = Snapshot {
        mode: Mode::Stopped,
        stopped_by: Some(ALICE.to_owned()),
        ..state()
    };
    assert_eq!(
        mode(&stopped, B, Mode::Open).unwrap_err(),
        WordFault::NotYours
    );
    assert_eq!(mode(&stopped, A, Mode::Open).unwrap().event, "reopened");
    // Stopped without a person's record (fail closed): any person with an active device may reopen.
    let failed = Snapshot {
        mode: Mode::Stopped,
        ..state()
    };
    assert_eq!(
        mode(&failed, B, Mode::Open).unwrap().event,
        "reopened-without-stopper"
    );
    // Anyone with a device may stop.
    assert!(mode(&state(), B, Mode::Stopped).is_ok());
}

#[test]
fn only_the_inviter_of_the_seat_decides_a_waiting_question_once() {
    let mut s = state();
    s.invitations.push(invited("seat-1", ALICE, None));
    s.calls = vec![
        GuardCall {
            call_id: "c1".into(),
            caller: "seat-1".into(),
            stage: "question".into(),
            risk: "reads-only".into(),
            digest: "digest-1".into(),
        },
        GuardCall {
            call_id: "c2".into(),
            caller: "seat-1".into(),
            stage: "approved".into(),
            risk: "reads-only".into(),
            digest: "digest-2".into(),
        },
    ];
    let plan = deciding(&s, A, "c1", "approve").unwrap();
    assert_eq!(plan.event, "call-approved");
    assert!(plan.writes.contains(&Write::SetStage {
        call_id: "c1".into(),
        stage: "approved"
    }));
    assert_eq!(
        deciding(&s, A, "c1", "refuse").unwrap().event,
        "call-refused"
    );
    assert_eq!(
        deciding(&s, A, "c1", "maybe").unwrap_err(),
        WordFault::DecisionInvalid
    );
    // A call that left the question, and one that does not exist, wait for nobody.
    assert_eq!(
        deciding(&s, A, "c2", "approve").unwrap_err(),
        WordFault::NoQuestion
    );
    assert_eq!(
        deciding(&s, A, "c9", "approve").unwrap_err(),
        WordFault::NoQuestion
    );
    // Bob did not invite the seat: the call answers like no call at all, whatever he names (no digest oracle).
    assert_eq!(
        deciding(&s, B, "c1", "approve").unwrap_err(),
        WordFault::NoQuestion
    );
    assert_eq!(
        deciding_with(&s, B, "c1", "approve", "another-digest").unwrap_err(),
        WordFault::NoQuestion
    );
    // The seat lost its invitation: nobody decides for it, and it answers like no call.
    s.invitations[0].ended_at = Some(NOW - 1);
    assert_eq!(
        deciding(&s, A, "c1", "approve").unwrap_err(),
        WordFault::NoQuestion
    );
}

#[test]
fn an_approval_needs_an_open_guard_a_releasable_risk_and_the_digest_of_the_call() {
    let mut s = state();
    s.invitations.push(invited("seat-1", ALICE, None));
    s.calls = vec![
        GuardCall {
            call_id: "c1".into(),
            caller: "seat-1".into(),
            stage: "question".into(),
            risk: "destroys".into(),
            digest: "digest-1".into(),
        },
        GuardCall {
            call_id: "c3".into(),
            caller: "seat-1".into(),
            stage: "question".into(),
            risk: "changes".into(),
            digest: "digest-3".into(),
        },
    ];
    // A class no release covers is only ever refused.
    assert_eq!(
        deciding(&s, A, "c1", "approve").unwrap_err(),
        WordFault::RiskNotReleasable
    );
    assert_eq!(
        deciding(&s, A, "c1", "refuse").unwrap().event,
        "call-refused"
    );
    // The approval names the very call it saw.
    assert_eq!(
        deciding_with(&s, A, "c3", "approve", "digest-1").unwrap_err(),
        WordFault::DigestMismatch
    );
    assert_eq!(
        deciding_with(&s, A, "c3", "approve", "digest-3")
            .unwrap()
            .event,
        "call-approved"
    );
    // A stopped guard approves nothing, but still lets a person refuse.
    s.mode = Mode::Stopped;
    assert_eq!(
        deciding_with(&s, A, "c3", "approve", "digest-3").unwrap_err(),
        WordFault::Stopped
    );
    assert_eq!(
        deciding_with(&s, A, "c3", "refuse", "digest-3")
            .unwrap()
            .event,
        "call-refused"
    );
}
