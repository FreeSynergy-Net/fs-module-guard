//! The words as the glue calls them: each one first checks that the witness was made for THIS word with THESE arguments, then plans, then records the
//! challenge of the call as the first write of the plan, so the same signature never plans a second time.
//!
//! Pattern: Decorator over the planners of `plan.rs`.

use crate::Mode;
use crate::plan;
use crate::plan_types::{Plan, Snapshot, WordFault, Write};
use crate::proof::Proven;

fn bound(proof: &Proven, mut plan: Plan) -> Plan {
    plan.writes
        .insert(0, Write::UseChallenge(proof.challenge().to_vec()));
    plan
}

/// `invite`, see [`plan::invite`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn invite(
    s: &Snapshot,
    proof: &Proven,
    participant: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    proof.require("guard.invite", &[("participant", participant)])?;
    plan::invite(s, proof, participant, now).map(|p| bound(proof, p))
}

/// `uninvite`, see [`plan::uninvite`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn uninvite(
    s: &Snapshot,
    proof: &Proven,
    participant: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    proof.require("guard.uninvite", &[("participant", participant)])?;
    plan::uninvite(s, proof, participant, now).map(|p| bound(proof, p))
}

/// `release`, see [`plan::release`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn release(
    s: &Snapshot,
    proof: &Proven,
    who: (&str, &str, &str),
    now: i64,
) -> Result<Plan, WordFault> {
    proof.require(
        "guard.release",
        &[("participant", who.0), ("program", who.1), ("risk", who.2)],
    )?;
    plan::release(s, proof, who, now).map(|p| bound(proof, p))
}

/// `revoke`, see [`plan::revoke`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn revoke(
    s: &Snapshot,
    proof: &Proven,
    who: (&str, &str, &str),
    now: i64,
) -> Result<Plan, WordFault> {
    proof.require(
        "guard.revoke",
        &[("participant", who.0), ("program", who.1), ("risk", who.2)],
    )?;
    plan::revoke(s, proof, who, now).map(|p| bound(proof, p))
}

/// `revoke-program`, see [`plan::revoke_program`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn revoke_program(
    s: &Snapshot,
    proof: &Proven,
    program: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    proof.require("guard.revoke-program", &[("program", program)])?;
    plan::revoke_program(s, proof, program, now).map(|p| bound(proof, p))
}

/// `stop` and `reopen`, see [`plan::set_mode`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn set_mode(s: &Snapshot, proof: &Proven, to: Mode) -> Result<Plan, WordFault> {
    let word = if to == Mode::Open {
        "guard.reopen"
    } else {
        "guard.stop"
    };
    proof.require(word, &[])?;
    plan::set_mode(s, proof, to).map(|p| bound(proof, p))
}

/// `enrol`, see [`plan::enrol`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn enrol(
    s: &Snapshot,
    proof: &Proven,
    check: &dyn crate::DeviceCheck,
    key: &str,
) -> Result<Plan, WordFault> {
    proof.require("guard.enrol", &[("publicKey", key)])?;
    plan::enrol(s, proof, check, key).map(|p| bound(proof, p))
}

/// `remove-device`, see [`plan::remove_device`].
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn remove_device(s: &Snapshot, proof: &Proven, key: &str, now: i64) -> Result<Plan, WordFault> {
    proof.require("guard.remove-device", &[("publicKey", key)])?;
    plan::remove_device(s, proof, key, now).map(|p| bound(proof, p))
}

/// `decide`, see `plan_decide.rs`.
///
/// # Errors
/// The refusals of the plan and [`WordFault::WrongCall`].
pub fn decide(
    s: &Snapshot,
    proof: &Proven,
    call_id: &str,
    decision: &str,
    digest: &str,
) -> Result<Plan, WordFault> {
    proof.require(
        "guard.decide",
        &[
            ("callId", call_id),
            ("decision", decision),
            ("digest", digest),
        ],
    )?;
    crate::plan_decide::decide(s, proof, call_id, decision, digest).map(|p| bound(proof, p))
}
