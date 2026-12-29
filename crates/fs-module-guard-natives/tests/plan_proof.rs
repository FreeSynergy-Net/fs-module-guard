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
    s.challenges[0].used = true;
    assert_eq!(
        ok(&s, A, "guard.invite").unwrap_err(),
        WordFault::ChallengeUsed
    );
    s.challenges[0].used = false;
    s.challenges[0].expires_at = NOW;
    assert_eq!(
        ok(&s, A, "guard.invite").unwrap_err(),
        WordFault::ChallengeExpired
    );
    s.challenges.clear();
    assert_eq!(
        ok(&s, A, "guard.invite").unwrap_err(),
        WordFault::ChallengeUnknown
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
    let message = call_message(GUARD, "guard.stop", &[], CHALLENGE);
    let domain = u32::try_from(DOMAIN.len()).unwrap().to_be_bytes();
    assert_eq!(&message[..4], &domain);
    assert_eq!(&message[4..4 + DOMAIN.len()], DOMAIN.as_bytes());
    let s = state();
    let short = b"too-short";
    let signature = call_message(GUARD, "guard.stop", &[], short);
    let refused = prove(
        &s,
        &Fake,
        &SignedCall {
            guard: GUARD,
            person: ALICE,
            public_key: KEY_A,
            word: "guard.stop",
            args: &[],
            challenge: short,
            signature: &signature,
        },
        NOW,
    );
    assert_eq!(refused.unwrap_err(), WordFault::ChallengeShort);
    assert!(short.len() < MIN_CHALLENGE);
}

#[test]
fn the_guard_issues_a_bounded_number_of_challenges_of_enough_bytes_and_each_expires() {
    let mut s = state();
    s.challenges.clear();
    assert_eq!(
        issue(&s, b"short".to_vec(), NOW).unwrap_err(),
        WordFault::ChallengeShort
    );
    let plan = issue(&s, b"challenge-0123456789".to_vec(), NOW).unwrap();
    assert_eq!(plan.event, "challenge-issued");
    assert_eq!(
        plan.writes,
        vec![Write::IssueChallenge {
            value: b"challenge-0123456789".to_vec(),
            expires_at: NOW + CHALLENGE_TTL_MS
        }]
    );
    for n in 0..MAX_OPEN_CHALLENGES {
        s.challenges.push(IssuedChallenge {
            value: format!("challenge-{n:010}").into_bytes(),
            expires_at: NOW + 1000,
            used: false,
        });
    }
    assert_eq!(
        issue(&s, b"challenge-0123456789".to_vec(), NOW).unwrap_err(),
        WordFault::ChallengeLimit
    );
    // Used and expired challenges do not count against the bound.
    s.challenges[0].used = true;
    assert!(issue(&s, b"challenge-0123456789".to_vec(), NOW).is_ok());
    assert!(issue(&s, b"challenge-0123456789".to_vec(), NOW + 2000).is_ok());
}

#[test]
fn a_signature_made_for_another_guard_is_good_nowhere_else() {
    let s = state();
    let args = [("participant", "seat-1")];
    let elsewhere = call_message("guard-host-2", "guard.invite", &args, CHALLENGE);
    let refused = prove(
        &s,
        &Fake,
        &SignedCall {
            guard: GUARD,
            person: ALICE,
            public_key: KEY_A,
            word: "guard.invite",
            args: &args,
            challenge: CHALLENGE,
            signature: &elsewhere,
        },
        NOW,
    );
    assert_eq!(refused.unwrap_err(), WordFault::ProofMissing);
}
