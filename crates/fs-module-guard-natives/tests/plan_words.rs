//! Rows of the words that change invitations, releases and devices: what each writes and when it refuses.
//!
//! Pattern: Table of rows.

mod plan_support;

use fs_module_guard_natives::*;
use plan_support::*;

#[test]
fn invite_writes_one_invitation_and_a_second_active_one_is_refused_but_an_ended_one_does_not_count()
{
    let mut s = state();
    let plan = inv(&s, A, "seat-1").unwrap();
    assert_eq!(plan.event, "invited");
    assert_eq!(creates(&plan)[0].0, "invitation");
    s.invitations.push(invited("seat-1", ALICE, None));
    assert_eq!(inv(&s, A, "seat-1").unwrap_err(), WordFault::AlreadyInvited);
    s.invitations[0].ended_at = Some(NOW - 1);
    assert!(inv(&s, A, "seat-1").is_ok());
}

#[test]
fn invite_takes_a_seat_name_of_the_allowed_characters_up_to_the_bound() {
    let s = state();
    for name in ["a", "Seat_1.b-2", "a".repeat(64).as_str()] {
        assert!(inv(&s, A, name).is_ok(), "{name:?}");
    }
}

#[test]
fn invite_refuses_a_seat_name_that_is_empty_or_could_equal_an_ended_tag() {
    let s = state();
    let long = "a".repeat(65);
    for name in [
        "",
        "ended:7",
        "a:b",
        "a b",
        "a/b",
        "caf\u{e9}",
        long.as_str(),
    ] {
        assert_eq!(
            inv(&s, A, name).unwrap_err(),
            WordFault::ParticipantInvalid,
            "{name:?}"
        );
    }
}

#[test]
fn uninvite_ends_the_invitation_and_every_active_release_of_the_seat_and_nothing_of_another() {
    let mut s = state();
    s.invitations.push(invited("seat-1", ALICE, None));
    s.releases = vec![
        released("seat-1", "notes", "reads-only", ALICE, None),
        released("seat-1", "notes", "changes", ALICE, Some(NOW - 5)),
        released("seat-2", "notes", "reads-only", ALICE, None),
    ];
    let plan = uninv(&s, A, "seat-1").unwrap();
    let ends = plan
        .writes
        .iter()
        .filter(|w| matches!(w, Write::End { .. }))
        .count();
    assert_eq!(
        ends, 2,
        "the invitation and the one active release: {plan:?}"
    );
    assert_eq!(uninv(&s, A, "seat-9").unwrap_err(), WordFault::NotInvited);
}

#[test]
fn release_needs_an_open_guard_a_known_risk_an_invited_seat_and_is_not_made_twice() {
    let mut s = state();
    s.invitations.push(invited("seat-1", ALICE, None));
    assert_eq!(
        rel(&s, A, ("seat-1", "notes", "reads-only")).unwrap().event,
        "released"
    );
    for (w, fault) in [
        (("seat-1", "notes", "destroys"), WordFault::RiskInvalid),
        (("seat-9", "notes", "reads-only"), WordFault::NotInvited),
    ] {
        assert_eq!(rel(&s, A, w).unwrap_err(), fault);
    }
    s.releases
        .push(released("seat-1", "notes", "reads-only", ALICE, None));
    assert_eq!(
        rel(&s, A, ("seat-1", "notes", "reads-only")).unwrap_err(),
        WordFault::AlreadyReleased
    );
    s.mode = Mode::Stopped;
    assert_eq!(
        rel(&s, A, ("seat-1", "notes", "changes")).unwrap_err(),
        WordFault::Stopped
    );
}

#[test]
fn revoke_ends_one_release_and_revoke_program_ends_every_active_release_of_the_program_the_person_made()
 {
    let mut s = state();
    s.releases = vec![
        released("seat-1", "notes", "reads-only", ALICE, None),
        released("seat-2", "notes", "changes", ALICE, None),
        released("seat-2", "mail", "reads-only", ALICE, None),
        released("seat-3", "notes", "reads-only", ALICE, Some(1)),
    ];
    let ends = |p: &Plan| {
        p.writes
            .iter()
            .filter(|w| matches!(w, Write::End { .. }))
            .count()
    };
    assert_eq!(
        ends(&rev(&s, A, ("seat-1", "notes", "reads-only")).unwrap()),
        1
    );
    assert_eq!(
        rev(&s, A, ("seat-3", "notes", "reads-only")).unwrap_err(),
        WordFault::NotReleased
    );
    assert_eq!(ends(&revprog(&s, A, "notes").unwrap()), 2);
    assert_eq!(
        revprog(&s, A, "nothing").unwrap_err(),
        WordFault::NotReleased
    );
}

#[test]
fn enrol_takes_a_new_curve_key_for_the_person_of_the_proof_and_never_a_key_that_was_ever_enrolled()
{
    let mut s = state();
    assert_eq!(enr(&s, A, "short").unwrap_err(), WordFault::KeyInvalid);
    assert_eq!(
        enr(&s, A, &KEY_C.to_uppercase()).unwrap_err(),
        WordFault::KeyInvalid
    );
    assert_eq!(
        enr(&s, A, &"d".repeat(64)).unwrap_err(),
        WordFault::KeyInvalid
    );
    let made = creates(&enr(&s, A, KEY_C).unwrap());
    assert!(made[0].1.contains(&("person", ALICE.to_owned())));
    assert_eq!(enr(&s, A, KEY_A).unwrap_err(), WordFault::KeyKnown);
    // Bob's key is Bob's, and an ended key never comes back.
    assert_eq!(enr(&s, A, KEY_B).unwrap_err(), WordFault::KeyKnown);
    s.devices.push(device(ALICE, KEY_C, Some(NOW - 1)));
    assert_eq!(enr(&s, A, KEY_C).unwrap_err(), WordFault::KeyKnown);
}

#[test]
fn remove_device_ends_one_key_of_the_signing_person_and_never_the_last_one() {
    let mut s = state();
    assert_eq!(rmdev(&s, A, KEY_A).unwrap_err(), WordFault::LastDevice);
    assert_eq!(rmdev(&s, A, KEY_B).unwrap_err(), WordFault::KeyUnknown);
    s.devices.push(device(ALICE, KEY_C, None));
    let plan = rmdev(&s, A, KEY_C).unwrap();
    assert_eq!(plan.event, "device-removed");
    assert!(plan.writes.iter().any(|w| matches!(
        w,
        Write::End {
            kind: "device-key",
            ..
        }
    )));
}
