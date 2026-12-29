//! Rows of the word plans: what every human-only word writes, and the closed refusal of every other case. No host, no store, no clock.
//!
//! Pattern: Table of rows.

use fs_module_guard_natives::{
    Device, Invitation, Mode, Proven, Release, Snapshot, WordFault, Write, enrol, invite, recover,
    release, remove_device, revoke, revoke_program, set_mode, uninvite,
};

const NOW: i64 = 1_794_823_200_000;
const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const KEY_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn proof() -> Proven {
    Proven::after_check(true).unwrap()
}

fn empty() -> Snapshot {
    Snapshot {
        mode: Mode::Open,
        invitations: vec![],
        releases: vec![],
        devices: vec![],
    }
}

fn invited(seat: &str, ended: Option<i64>) -> Invitation {
    Invitation {
        participant: seat.into(),
        ended_at: ended,
    }
}

fn released(seat: &str, program: &str, risk: &str, ended: Option<i64>) -> Release {
    Release {
        participant: seat.into(),
        program: program.into(),
        risk: risk.into(),
        ended_at: ended,
    }
}

fn device(person: &str, key: &str, ended: Option<i64>) -> Device {
    Device {
        person: person.into(),
        public_key: key.into(),
        ended_at: ended,
    }
}

#[test]
fn no_word_is_planned_without_a_verified_device_proof() {
    assert_eq!(
        Proven::after_check(false).unwrap_err(),
        WordFault::ProofMissing
    );
    assert_eq!(WordFault::ProofMissing.code(), "guard-proof-missing");
}

#[test]
fn invite_writes_one_invitation_and_a_second_active_one_is_refused_but_an_ended_one_does_not_count()
{
    let plan = invite(&empty(), &proof(), "seat-1", "person-1", NOW).unwrap();
    assert_eq!(plan.event, "invited");
    assert!(matches!(
        &plan.writes[..],
        [Write::Create {
            kind: "invitation",
            ..
        }]
    ));
    let mut s = empty();
    s.invitations.push(invited("seat-1", None));
    assert_eq!(
        invite(&s, &proof(), "seat-1", "person-1", NOW).unwrap_err(),
        WordFault::AlreadyInvited
    );
    s.invitations[0].ended_at = Some(NOW - 1);
    assert!(invite(&s, &proof(), "seat-1", "person-1", NOW).is_ok());
}

#[test]
fn uninvite_ends_the_invitation_and_every_active_release_of_the_seat_and_nothing_of_another() {
    let mut s = empty();
    s.invitations.push(invited("seat-1", None));
    s.releases = vec![
        released("seat-1", "notes", "reads-only", None),
        released("seat-1", "notes", "changes", Some(NOW - 5)),
        released("seat-2", "notes", "reads-only", None),
    ];
    let plan = uninvite(&s, &proof(), "seat-1", NOW).unwrap();
    assert_eq!(
        plan.writes.len(),
        2,
        "the invitation and the one active release: {plan:?}"
    );
    assert_eq!(
        uninvite(&empty(), &proof(), "seat-1", NOW).unwrap_err(),
        WordFault::NotInvited
    );
}

#[test]
fn release_needs_an_open_guard_a_known_risk_an_invited_seat_and_is_not_made_twice() {
    let mut s = empty();
    s.invitations.push(invited("seat-1", None));
    let ok = release(
        &s,
        &proof(),
        ("seat-1", "notes", "reads-only"),
        "person-1",
        NOW,
    )
    .unwrap();
    assert_eq!(ok.event, "released");
    for (who, fault) in [
        (("seat-1", "notes", "destroys"), WordFault::RiskInvalid),
        (("seat-9", "notes", "reads-only"), WordFault::NotInvited),
    ] {
        assert_eq!(
            release(&s, &proof(), who, "person-1", NOW).unwrap_err(),
            fault
        );
    }
    s.releases
        .push(released("seat-1", "notes", "reads-only", None));
    assert_eq!(
        release(
            &s,
            &proof(),
            ("seat-1", "notes", "reads-only"),
            "person-1",
            NOW
        )
        .unwrap_err(),
        WordFault::AlreadyReleased
    );
    s.mode = Mode::Stopped;
    assert_eq!(
        release(
            &s,
            &proof(),
            ("seat-1", "notes", "changes"),
            "person-1",
            NOW
        )
        .unwrap_err(),
        WordFault::Stopped
    );
}

#[test]
fn revoke_ends_one_release_and_revoke_program_ends_every_active_one_of_the_program() {
    let mut s = empty();
    s.releases = vec![
        released("seat-1", "notes", "reads-only", None),
        released("seat-2", "notes", "changes", None),
        released("seat-2", "mail", "reads-only", None),
        released("seat-3", "notes", "reads-only", Some(1)),
    ];
    assert_eq!(
        revoke(&s, &proof(), ("seat-1", "notes", "reads-only"), NOW)
            .unwrap()
            .writes
            .len(),
        1
    );
    assert_eq!(
        revoke(&s, &proof(), ("seat-3", "notes", "reads-only"), NOW).unwrap_err(),
        WordFault::NotReleased
    );
    assert_eq!(
        revoke_program(&s, &proof(), "notes", NOW)
            .unwrap()
            .writes
            .len(),
        2
    );
    assert_eq!(
        revoke_program(&s, &proof(), "nothing", NOW).unwrap_err(),
        WordFault::NotReleased
    );
}

#[test]
fn stop_and_reopen_change_the_mode_once_and_say_so_when_it_is_already_so() {
    let open = empty();
    assert_eq!(
        set_mode(&open, &proof(), Mode::Stopped).unwrap().writes,
        vec![Write::SetMode(Mode::Stopped)]
    );
    assert_eq!(
        set_mode(&open, &proof(), Mode::Open).unwrap_err(),
        WordFault::ModeUnchanged
    );
    let stopped = Snapshot {
        mode: Mode::Stopped,
        ..empty()
    };
    assert_eq!(
        set_mode(&stopped, &proof(), Mode::Open).unwrap().event,
        "reopened"
    );
}

#[test]
fn enrol_takes_a_new_well_formed_key_remove_keeps_one_and_recover_is_only_for_a_person_with_none() {
    let mut s = empty();
    assert_eq!(
        enrol(&s, &proof(), "person-1", "short").unwrap_err(),
        WordFault::KeyInvalid
    );
    assert_eq!(
        enrol(&s, &proof(), "person-1", &KEY_A.to_uppercase()).unwrap_err(),
        WordFault::KeyInvalid
    );
    assert!(enrol(&s, &proof(), "person-1", KEY_A).is_ok());
    s.devices.push(device("person-1", KEY_A, None));
    assert_eq!(
        enrol(&s, &proof(), "person-1", KEY_A).unwrap_err(),
        WordFault::KeyKnown
    );
    assert_eq!(
        remove_device(&s, &proof(), "person-1", KEY_A, NOW).unwrap_err(),
        WordFault::LastDevice
    );
    assert_eq!(
        remove_device(&s, &proof(), "person-1", KEY_B, NOW).unwrap_err(),
        WordFault::KeyUnknown
    );
    assert_eq!(
        recover(&s, &proof(), "person-1", KEY_B).unwrap_err(),
        WordFault::HasDevice
    );
    s.devices.push(device("person-1", KEY_B, None));
    assert_eq!(
        remove_device(&s, &proof(), "person-1", KEY_A, NOW)
            .unwrap()
            .event,
        "device-removed"
    );
    s.devices
        .iter_mut()
        .for_each(|d| d.ended_at = Some(NOW - 1));
    assert_eq!(
        recover(&s, &proof(), "person-1", KEY_B).unwrap().event,
        "recovered"
    );
}
