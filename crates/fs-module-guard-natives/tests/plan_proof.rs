//! Rows of the proof: who may sign for whom, the one-time challenge, and the message a device signs.
//!
//! Pattern: Table of rows.

mod plan_support;

use fs_module_guard_natives::*;
use plan_support::*;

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
