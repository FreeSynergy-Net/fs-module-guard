//! Rows of the word plans: what every human-only word writes, and the closed refusal of every other case. No host, no store, no clock.
//!
//! Pattern: Table of rows. The stand-in check "signs" a call by repeating its message, so a signature is good for exactly one word, one set of
//! arguments and one challenge.

use fs_module_guard_natives::{
    DOMAIN, Device, DeviceCheck, GuardCall, Invitation, MIN_CHALLENGE, Mode, Plan, Release,
    SignedCall, Snapshot, WordFault, Write, call_message, decide, enrol, invite, prove, release,
    remove_device, revoke, revoke_program, set_mode, uninvite,
};

const NOW: i64 = 1_794_823_200_000;
const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const KEY_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const KEY_C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const ALICE: &str = "person-alice";
const BOB: &str = "person-bob";
const A: (&str, &str) = (ALICE, KEY_A);
const B: (&str, &str) = (BOB, KEY_B);
const CHALLENGE: &[u8] = b"challenge-0123456789";

/// A stand-in for the ed25519 check: a signature is good when it is the message itself.
struct Fake;

impl DeviceCheck for Fake {
    fn verify(&self, _: &str, message: &[u8], signature: &[u8]) -> bool {
        signature == message
    }

    fn is_key(&self, public_key: &str) -> bool {
        !public_key.starts_with("dddd")
    }
}

type Who = (&'static str, &'static str);
type Seat3<'a> = (&'a str, &'a str, &'a str);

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
        used_challenges: vec![],
        stopped_by: None,
        calls: vec![],
    }
}

fn invited(seat: &str, by: &str, ended: Option<i64>) -> Invitation {
    Invitation {
        participant: seat.into(),
        by: by.into(),
        ended_at: ended,
    }
}

fn released(seat: &str, program: &str, risk: &str, by: &str, ended: Option<i64>) -> Release {
    Release {
        participant: seat.into(),
        program: program.into(),
        risk: risk.into(),
        by: by.into(),
        ended_at: ended,
    }
}

/// A call as the glue builds it: the signature is over the message of THIS word and these arguments.
fn call<'a>(
    s: &Snapshot,
    who: Who,
    word: &str,
    args: &[(&str, &str)],
    sign_word: &str,
) -> Result<fs_module_guard_natives::Proven, WordFault> {
    let signature = call_message(sign_word, args, CHALLENGE);
    prove(
        s,
        &Fake,
        &SignedCall {
            person: who.0,
            public_key: who.1,
            word,
            args,
            challenge: CHALLENGE,
            signature: &signature,
        },
    )
}

fn inv(s: &Snapshot, who: Who, seat: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.invite",
        &[("participant", seat)],
        "guard.invite",
    )?;
    invite(s, &p, seat, NOW)
}

fn uninv(s: &Snapshot, who: Who, seat: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.uninvite",
        &[("participant", seat)],
        "guard.uninvite",
    )?;
    uninvite(s, &p, seat, NOW)
}

fn args3<'a>(w: Seat3<'a>) -> [(&'a str, &'a str); 3] {
    [("participant", w.0), ("program", w.1), ("risk", w.2)]
}

fn rel(s: &Snapshot, who: Who, w: Seat3<'_>) -> Result<Plan, WordFault> {
    let p = call(s, who, "guard.release", &args3(w), "guard.release")?;
    release(s, &p, w, NOW)
}

fn rev(s: &Snapshot, who: Who, w: Seat3<'_>) -> Result<Plan, WordFault> {
    let p = call(s, who, "guard.revoke", &args3(w), "guard.revoke")?;
    revoke(s, &p, w, NOW)
}

fn revprog(s: &Snapshot, who: Who, program: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.revoke-program",
        &[("program", program)],
        "guard.revoke-program",
    )?;
    revoke_program(s, &p, program, NOW)
}

fn mode(s: &Snapshot, who: Who, to: Mode) -> Result<Plan, WordFault> {
    let word = if to == Mode::Open {
        "guard.reopen"
    } else {
        "guard.stop"
    };
    let p = call(s, who, word, &[], word)?;
    set_mode(s, &p, to)
}

fn enr(s: &Snapshot, who: Who, key: &str) -> Result<Plan, WordFault> {
    let p = call(s, who, "guard.enrol", &[("publicKey", key)], "guard.enrol")?;
    enrol(s, &p, &Fake, key)
}

fn rmdev(s: &Snapshot, who: Who, key: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.remove-device",
        &[("publicKey", key)],
        "guard.remove-device",
    )?;
    remove_device(s, &p, key, NOW)
}

fn creates(plan: &Plan) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    plan.writes
        .iter()
        .filter_map(|w| match w {
            Write::Create { kind, fields } => Some((*kind, fields.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_proof_needs_an_active_device_of_the_named_person_a_verified_signature_and_a_fresh_challenge() {
    let mut s = state();
    let args = [("participant", "seat-1")];
    let ok = |s: &Snapshot, who: Who, signed: &str| call(s, who, "guard.invite", &args, signed);
    assert!(ok(&s, A, "guard.invite").is_ok());
    // Alice's key does not prove Bob; a key nobody enrolled proves nobody; a signature over another word proves nothing.
    assert_eq!(
        ok(&s, (BOB, KEY_A), "guard.invite").unwrap_err(),
        WordFault::ProofMissing
    );
    assert_eq!(
        ok(&s, (ALICE, KEY_C), "guard.invite").unwrap_err(),
        WordFault::ProofMissing
    );
    assert_eq!(
        ok(&s, A, "guard.release").unwrap_err(),
        WordFault::ProofMissing
    );
    s.used_challenges.push(CHALLENGE.to_vec());
    assert_eq!(
        ok(&s, A, "guard.invite").unwrap_err(),
        WordFault::ChallengeUsed
    );
    let mut ended = state();
    ended.devices[0].ended_at = Some(NOW - 1);
    assert_eq!(
        ok(&ended, A, "guard.invite").unwrap_err(),
        WordFault::ProofMissing
    );
}

#[test]
fn a_witness_plans_only_the_word_and_the_arguments_it_was_signed_for_and_records_its_challenge() {
    let s = state();
    let p = call(
        &s,
        A,
        "guard.invite",
        &[("participant", "seat-1")],
        "guard.invite",
    )
    .unwrap();
    // The same witness cannot plan another seat, nor another word.
    assert_eq!(
        invite(&s, &p, "seat-2", NOW).unwrap_err(),
        WordFault::WrongCall
    );
    assert_eq!(
        uninvite(&s, &p, "seat-1", NOW).unwrap_err(),
        WordFault::WrongCall
    );
    let plan = invite(&s, &p, "seat-1", NOW).unwrap();
    assert_eq!(plan.writes[0], Write::UseChallenge(CHALLENGE.to_vec()));
}

#[test]
fn a_plan_acts_for_the_person_of_the_proof_and_for_nobody_else() {
    let s = state();
    for (who, person) in [(A, ALICE), (B, BOB)] {
        let made = creates(&inv(&s, who, "seat-1").unwrap());
        assert!(made[0].1.contains(&("by", person.to_owned())), "{made:?}");
    }
}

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
    assert_eq!(mode(&stopped, A, Mode::Open).unwrap().event, "reopened");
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
fn a_signed_message_starts_with_the_domain_and_a_short_challenge_is_refused() {
    let message = call_message("guard.stop", &[], CHALLENGE);
    let domain = u32::try_from(DOMAIN.len()).unwrap().to_be_bytes();
    assert_eq!(&message[..4], &domain);
    assert_eq!(&message[4..4 + DOMAIN.len()], DOMAIN.as_bytes());
    let s = state();
    let short = b"too-short";
    let signature = call_message("guard.stop", &[], short);
    let refused = prove(
        &s,
        &Fake,
        &SignedCall {
            person: ALICE,
            public_key: KEY_A,
            word: "guard.stop",
            args: &[],
            challenge: short,
            signature: &signature,
        },
    );
    assert_eq!(refused.unwrap_err(), WordFault::ChallengeShort);
    assert!(short.len() < MIN_CHALLENGE);
}

fn deciding(s: &Snapshot, who: Who, call_id: &str, decision: &str) -> Result<Plan, WordFault> {
    let args = [("callId", call_id), ("decision", decision)];
    let p = call(s, who, "guard.decide", &args, "guard.decide")?;
    decide(s, &p, call_id, decision)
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
        },
        GuardCall {
            call_id: "c2".into(),
            caller: "seat-1".into(),
            stage: "approved".into(),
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
    // Bob did not invite the seat.
    assert_eq!(
        deciding(&s, B, "c1", "approve").unwrap_err(),
        WordFault::NotYours
    );
    // The seat lost its invitation: nobody decides for it.
    s.invitations[0].ended_at = Some(NOW - 1);
    assert_eq!(
        deciding(&s, A, "c1", "approve").unwrap_err(),
        WordFault::NotInvited
    );
}
