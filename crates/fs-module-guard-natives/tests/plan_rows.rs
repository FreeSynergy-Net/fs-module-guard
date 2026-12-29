//! Rows of the word plans: what every human-only word writes, and the closed refusal of every other case. No host, no store, no clock.
//!
//! Pattern: Table of rows.

use fs_module_guard_natives::{
    Device, DeviceCheck, Invitation, Mode, Proven, Release, SignedCall, Snapshot, WordFault, Write,
    enrol, invite, prove, release, remove_device, revoke, revoke_program, set_mode, uninvite,
};

const NOW: i64 = 1_794_823_200_000;
const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const KEY_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const KEY_C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const ALICE: &str = "person-alice";
const BOB: &str = "person-bob";

/// A stand-in for the ed25519 check: a signature verifies when it is exactly `ok`.
struct Fake;

impl DeviceCheck for Fake {
    fn verify(&self, _: &str, _: &[u8], signature: &[u8]) -> bool {
        signature == b"ok"
    }

    fn is_key(&self, public_key: &str) -> bool {
        !public_key.starts_with("dddd")
    }
}

fn device(person: &str, key: &str, ended: Option<i64>) -> Device {
    Device {
        person: person.into(),
        public_key: key.into(),
        ended_at: ended,
    }
}

/// A guard with one active device each for Alice (key A) and Bob (key B).
fn state() -> Snapshot {
    Snapshot {
        mode: Mode::Open,
        invitations: vec![],
        releases: vec![],
        devices: vec![device(ALICE, KEY_A, None), device(BOB, KEY_B, None)],
    }
}

fn proof(s: &Snapshot, person: &str, key: &str) -> Proven {
    let call = SignedCall {
        person,
        public_key: key,
        message: b"digest",
        signature: b"ok",
    };
    prove(s, &Fake, &call).unwrap()
}

fn invited(seat: &str, ended: Option<i64>) -> Invitation {
    Invitation {
        participant: seat.into(),
        by: ALICE.into(),
        ended_at: ended,
    }
}

fn released(seat: &str, program: &str, risk: &str, ended: Option<i64>) -> Release {
    Release {
        participant: seat.into(),
        program: program.into(),
        risk: risk.into(),
        by: ALICE.into(),
        ended_at: ended,
    }
}

#[test]
fn a_proof_needs_an_active_device_of_the_named_person_and_a_verified_signature() {
    let mut s = state();
    let sign = |person, key, signature| SignedCall {
        person,
        public_key: key,
        message: b"digest",
        signature,
    };
    assert!(prove(&s, &Fake, &sign(ALICE, KEY_A, b"ok")).is_ok());
    // Alice's key does not prove Bob; a key nobody enrolled proves nobody; a bad signature proves nothing.
    for call in [
        sign(BOB, KEY_A, b"ok"),
        sign(ALICE, KEY_C, b"ok"),
        sign(ALICE, KEY_A, b"forged"),
    ] {
        assert_eq!(
            prove(&s, &Fake, &call).unwrap_err(),
            WordFault::ProofMissing
        );
    }
    s.devices[0].ended_at = Some(NOW - 1);
    assert_eq!(
        prove(&s, &Fake, &sign(ALICE, KEY_A, b"ok")).unwrap_err(),
        WordFault::ProofMissing,
        "an ended key proves nothing"
    );
}

#[test]
fn a_plan_acts_for_the_person_of_the_proof_and_for_nobody_else() {
    let s = state();
    let plan = invite(&s, &proof(&s, ALICE, KEY_A), "seat-1", NOW).unwrap();
    let Write::Create { fields, .. } = &plan.writes[0] else {
        panic!("a create")
    };
    assert!(fields.contains(&("by", ALICE.to_owned())));
    let other = invite(&s, &proof(&s, BOB, KEY_B), "seat-2", NOW).unwrap();
    let Write::Create { fields, .. } = &other.writes[0] else {
        panic!("a create")
    };
    assert!(fields.contains(&("by", BOB.to_owned())));
}

#[test]
fn invite_writes_one_invitation_and_a_second_active_one_is_refused_but_an_ended_one_does_not_count()
{
    let mut s = state();
    let p = proof(&s, ALICE, KEY_A);
    let plan = invite(&s, &p, "seat-1", NOW).unwrap();
    assert_eq!(plan.event, "invited");
    assert!(matches!(
        &plan.writes[..],
        [Write::Create {
            kind: "invitation",
            ..
        }]
    ));
    s.invitations.push(invited("seat-1", None));
    assert_eq!(
        invite(&s, &p, "seat-1", NOW).unwrap_err(),
        WordFault::AlreadyInvited
    );
    s.invitations[0].ended_at = Some(NOW - 1);
    assert!(invite(&s, &p, "seat-1", NOW).is_ok());
}

#[test]
fn uninvite_ends_the_invitation_and_every_active_release_of_the_seat_and_nothing_of_another() {
    let mut s = state();
    s.invitations.push(invited("seat-1", None));
    s.releases = vec![
        released("seat-1", "notes", "reads-only", None),
        released("seat-1", "notes", "changes", Some(NOW - 5)),
        released("seat-2", "notes", "reads-only", None),
    ];
    let p = proof(&s, ALICE, KEY_A);
    let plan = uninvite(&s, &p, "seat-1", NOW).unwrap();
    assert_eq!(
        plan.writes.len(),
        2,
        "the invitation and the one active release: {plan:?}"
    );
    assert_eq!(
        uninvite(&s, &p, "seat-9", NOW).unwrap_err(),
        WordFault::NotInvited
    );
}

#[test]
fn release_needs_an_open_guard_a_known_risk_an_invited_seat_and_is_not_made_twice() {
    let mut s = state();
    s.invitations.push(invited("seat-1", None));
    let p = proof(&s, ALICE, KEY_A);
    let ok = release(&s, &p, ("seat-1", "notes", "reads-only"), NOW).unwrap();
    assert_eq!(ok.event, "released");
    for (who, fault) in [
        (("seat-1", "notes", "destroys"), WordFault::RiskInvalid),
        (("seat-9", "notes", "reads-only"), WordFault::NotInvited),
    ] {
        assert_eq!(release(&s, &p, who, NOW).unwrap_err(), fault);
    }
    s.releases
        .push(released("seat-1", "notes", "reads-only", None));
    assert_eq!(
        release(&s, &p, ("seat-1", "notes", "reads-only"), NOW).unwrap_err(),
        WordFault::AlreadyReleased
    );
    s.mode = Mode::Stopped;
    assert_eq!(
        release(&s, &p, ("seat-1", "notes", "changes"), NOW).unwrap_err(),
        WordFault::Stopped
    );
}

#[test]
fn revoke_ends_one_release_and_revoke_program_ends_every_active_one_of_the_program() {
    let mut s = state();
    s.releases = vec![
        released("seat-1", "notes", "reads-only", None),
        released("seat-2", "notes", "changes", None),
        released("seat-2", "mail", "reads-only", None),
        released("seat-3", "notes", "reads-only", Some(1)),
    ];
    let p = proof(&s, ALICE, KEY_A);
    assert_eq!(
        revoke(&s, &p, ("seat-1", "notes", "reads-only"), NOW)
            .unwrap()
            .writes
            .len(),
        1
    );
    assert_eq!(
        revoke(&s, &p, ("seat-3", "notes", "reads-only"), NOW).unwrap_err(),
        WordFault::NotReleased
    );
    assert_eq!(
        revoke_program(&s, &p, "notes", NOW).unwrap().writes.len(),
        2
    );
    assert_eq!(
        revoke_program(&s, &p, "nothing", NOW).unwrap_err(),
        WordFault::NotReleased
    );
}

#[test]
fn stop_and_reopen_change_the_mode_once_and_say_so_when_it_is_already_so() {
    let open = state();
    let p = proof(&open, ALICE, KEY_A);
    assert_eq!(
        set_mode(&open, &p, Mode::Stopped).unwrap().writes,
        vec![Write::SetMode(Mode::Stopped)]
    );
    assert_eq!(
        set_mode(&open, &p, Mode::Open).unwrap_err(),
        WordFault::ModeUnchanged
    );
    let stopped = Snapshot {
        mode: Mode::Stopped,
        ..state()
    };
    assert_eq!(
        set_mode(&stopped, &p, Mode::Open).unwrap().event,
        "reopened"
    );
}

#[test]
fn enrol_takes_a_new_well_formed_key_for_the_person_of_the_proof_and_never_a_key_that_was_ever_enrolled()
 {
    let mut s = state();
    let p = proof(&s, ALICE, KEY_A);
    assert_eq!(
        enrol(&s, &p, &Fake, "short").unwrap_err(),
        WordFault::KeyInvalid
    );
    assert_eq!(
        enrol(&s, &p, &Fake, &KEY_C.to_uppercase()).unwrap_err(),
        WordFault::KeyInvalid
    );
    let plan = enrol(&s, &p, &Fake, KEY_C).unwrap();
    let Write::Create { fields, .. } = &plan.writes[0] else {
        panic!("a create")
    };
    assert!(fields.contains(&("person", ALICE.to_owned())));
    assert_eq!(
        enrol(&s, &p, &Fake, KEY_A).unwrap_err(),
        WordFault::KeyKnown
    );
    // Bob's key is Bob's: Alice cannot take it, and an ended key never comes back.
    assert_eq!(
        enrol(&s, &p, &Fake, KEY_B).unwrap_err(),
        WordFault::KeyKnown
    );
    s.devices.push(device(ALICE, KEY_C, Some(NOW - 1)));
    assert_eq!(
        enrol(&s, &p, &Fake, KEY_C).unwrap_err(),
        WordFault::KeyKnown
    );
}

#[test]
fn remove_device_ends_one_key_of_the_signing_person_and_never_the_last_one() {
    let mut s = state();
    let p = proof(&s, ALICE, KEY_A);
    assert_eq!(
        remove_device(&s, &p, KEY_A, NOW).unwrap_err(),
        WordFault::LastDevice
    );
    // Bob's key is not Alice's to remove.
    assert_eq!(
        remove_device(&s, &p, KEY_B, NOW).unwrap_err(),
        WordFault::KeyUnknown
    );
    s.devices.push(device(ALICE, KEY_C, None));
    let plan = remove_device(&s, &p, KEY_C, NOW).unwrap();
    assert_eq!(plan.event, "device-removed");
    assert!(matches!(
        &plan.writes[..],
        [Write::End {
            kind: "device-key",
            ..
        }]
    ));
}

#[test]
fn nobody_ends_or_extends_what_another_person_decided() {
    let mut s = state();
    s.invitations.push(invited("seat-1", None));
    s.releases = vec![
        released("seat-1", "notes", "reads-only", None),
        Release {
            by: BOB.into(),
            ..released("seat-1", "mail", "reads-only", None)
        },
    ];
    let bob = proof(&s, BOB, KEY_B);
    let alice = proof(&s, ALICE, KEY_A);
    // Bob did not invite seat-1: he can neither take the invitation back nor release for it.
    assert_eq!(
        uninvite(&s, &bob, "seat-1", NOW).unwrap_err(),
        WordFault::NotYours
    );
    assert_eq!(
        release(&s, &bob, ("seat-1", "files", "reads-only"), NOW).unwrap_err(),
        WordFault::NotYours
    );
    // Bob can take back only what he released himself.
    assert_eq!(
        revoke(&s, &bob, ("seat-1", "notes", "reads-only"), NOW).unwrap_err(),
        WordFault::NotYours
    );
    assert_eq!(
        revoke(&s, &bob, ("seat-1", "mail", "reads-only"), NOW)
            .unwrap()
            .writes
            .len(),
        1
    );
    // revoke-program touches only the releases of the proven person.
    assert_eq!(
        revoke_program(&s, &alice, "mail", NOW).unwrap_err(),
        WordFault::NotReleased
    );
    assert_eq!(
        revoke_program(&s, &bob, "mail", NOW).unwrap().writes.len(),
        1
    );
    assert_eq!(
        revoke_program(&s, &bob, "notes", NOW).unwrap_err(),
        WordFault::NotReleased
    );
}

#[test]
fn enrol_refuses_a_key_that_is_no_point_of_the_curve() {
    let s = state();
    let p = proof(&s, ALICE, KEY_A);
    let dead = "d".repeat(64);
    assert_eq!(
        enrol(&s, &p, &Fake, &dead).unwrap_err(),
        WordFault::KeyInvalid
    );
}
