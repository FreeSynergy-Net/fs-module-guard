//! One row per refusal reason: what the guard says inside (`Refusal`) and what the door sees
//! (`DecisionRefusal`, or "unavailable"). A new reason does not compile until it has a row here, so
//! the AI-marked refusal cannot silently become "invalid" at the guard.

use std::collections::HashSet;

use fs_guard::{GuardError, Refusal};
use fs_kernel_interfaces::module::Refusal as DoorRefusal;
use fs_module_message_contract::ToolCallRisk;
use fs_module_message_contract::refusal::DecisionRefusal as P;

/// Every reason, once. `index` is an exhaustive match without a wildcard, and the test below proves
/// the list holds each index once, so a variant missing here or in `index` fails to build or to run.
fn all() -> Vec<Refusal> {
    vec![
        Refusal::Stopped,
        Refusal::NotReleased,
        Refusal::NotInvited,
        Refusal::NeverForAi,
        Refusal::BadName,
        Refusal::Paused,
        Refusal::TooManyAsked,
        Refusal::Unavailable,
        Refusal::LastOwnerKey,
        Refusal::TooManyQuestions,
        Refusal::RetryTooSoon,
        Refusal::RetriesExhausted,
        Refusal::NoWayToAsk,
        Refusal::NotRecorded,
        Refusal::Empty("field"),
        Refusal::UnknownCall,
        Refusal::SettledCall,
        Refusal::RunningCall,
        Refusal::UnknownOption,
        Refusal::SignerNotAskedOf,
        Refusal::DigestMismatch,
        Refusal::RevisionMismatch,
        Refusal::Replayed,
        Refusal::Expired,
        Refusal::BadProof,
        Refusal::SignerIsAi,
        Refusal::NotPermitted,
        Refusal::NotReleasable(ToolCallRisk::Destroys),
        Refusal::AlreadyInvited,
        Refusal::IdentityConflict,
        Refusal::AlreadyOpen,
        Refusal::Damaged,
        Refusal::BadKey,
        Refusal::NotEnrollable("why"),
    ]
}

fn index(r: &Refusal) -> usize {
    match r {
        Refusal::Stopped => 0,
        Refusal::NotReleased => 1,
        Refusal::NotInvited => 2,
        Refusal::NeverForAi => 3,
        Refusal::BadName => 4,
        Refusal::Paused => 5,
        Refusal::TooManyAsked => 6,
        Refusal::Unavailable => 7,
        Refusal::LastOwnerKey => 8,
        Refusal::TooManyQuestions => 9,
        Refusal::RetryTooSoon => 10,
        Refusal::RetriesExhausted => 11,
        Refusal::NoWayToAsk => 12,
        Refusal::NotRecorded => 13,
        Refusal::Empty(_) => 14,
        Refusal::UnknownCall => 15,
        Refusal::SettledCall => 16,
        Refusal::RunningCall => 17,
        Refusal::UnknownOption => 18,
        Refusal::SignerNotAskedOf => 19,
        Refusal::DigestMismatch => 20,
        Refusal::RevisionMismatch => 21,
        Refusal::Replayed => 22,
        Refusal::Expired => 23,
        Refusal::BadProof => 24,
        Refusal::SignerIsAi => 25,
        Refusal::NotPermitted => 26,
        Refusal::NotReleasable(_) => 27,
        Refusal::AlreadyInvited => 28,
        Refusal::IdentityConflict => 29,
        Refusal::AlreadyOpen => 30,
        Refusal::Damaged => 31,
        Refusal::BadKey => 32,
        Refusal::NotEnrollable(_) => 33,
    }
}

/// What the door names for a decision refused for this reason. The three named ones are the only
/// ones that are not "invalid"; everything else listed here is deliberately `Invalid`.
fn named(r: &Refusal) -> P {
    match r {
        Refusal::DigestMismatch | Refusal::RevisionMismatch => P::Stale,
        Refusal::SettledCall => P::Settled,
        Refusal::SignerNotAskedOf => P::NotAskedOf,
        _ => P::Invalid,
    }
}

#[test]
fn the_list_holds_every_reason_once() {
    let seen: HashSet<usize> = all().iter().map(index).collect();
    assert_eq!(seen.len(), all().len());
    assert_eq!(seen.len(), 34);
}

#[test]
fn every_reason_answers_its_named_problem() {
    for r in all() {
        assert_eq!(r.decision_refusal(), named(&r), "{r:?}");
    }
}

#[test]
fn the_door_sees_the_named_problem_and_unavailable_stays_unavailable() {
    for r in all() {
        let door: DoorRefusal = GuardError::Refused(r.clone()).into();
        if r == Refusal::Unavailable {
            assert!(
                P::of(&door).is_none(),
                "{r:?} must not read as a decision problem"
            );
        } else {
            assert_eq!(P::of(&door), Some(named(&r)), "{r:?}");
        }
    }
}

#[test]
fn what_is_not_a_refusal_is_unavailable_never_a_decision_problem() {
    for e in [
        GuardError::NotPersisted("x".into()),
        GuardError::AttachRefused("x".into()),
        GuardError::DoneNotShown("x".into()),
    ] {
        let door: DoorRefusal = e.into();
        assert!(P::of(&door).is_none());
    }
}

#[test]
fn the_ai_marked_refusal_stays_its_own_reason_with_its_own_text() {
    // The door says `Invalid` for it (the contract has no name for it) but inside it is not
    // confused with the other proof refusals: its text and its value differ.
    let ai = Refusal::SignerIsAi;
    assert_eq!(ai.decision_refusal(), P::Invalid);
    for other in [
        Refusal::Replayed,
        Refusal::UnknownCall,
        Refusal::BadProof,
        Refusal::Expired,
    ] {
        assert_ne!(ai, other);
        assert_ne!(ai.to_string(), other.to_string());
    }
    assert_eq!(ai.to_string(), "the signer is marked as AI");
    assert_eq!(Refusal::Replayed.to_string(), "this proof was used before");
    assert_eq!(Refusal::UnknownCall.to_string(), "no such call");
}

#[test]
fn every_reason_has_a_text_of_its_own() {
    let texts: HashSet<String> = all().iter().map(ToString::to_string).collect();
    assert_eq!(texts.len(), all().len());
}
