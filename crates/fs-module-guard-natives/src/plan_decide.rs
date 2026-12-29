//! The word `decide`: the person who invited an AI seat answers one waiting question of that seat.
//!
//! Pattern: Command planner (see `plan.rs`).

use crate::plan_types::{Plan, RISKS, Snapshot, WordFault, Write};
use crate::proof::Proven;
use crate::{Mode, Standing, standing};

/// `decide`: the person who invited the AI seat answers the question of one call of that seat, once: `approve` or `refuse`.
///
/// # Errors
/// [`WordFault::DecisionInvalid`]; [`WordFault::NoQuestion`] for no such call, a call that left the stage `question`, and a call of a seat the person did
/// not invite (the same answer, so nobody learns that another person's seat is waiting); then [`WordFault::DigestMismatch`], [`WordFault::Stopped`] and
/// [`WordFault::RiskNotReleasable`] for the person who owns the seat.
pub(crate) fn decide(
    s: &Snapshot,
    proof: &Proven,
    call_id: &str,
    decision: &str,
    digest: &str,
) -> Result<Plan, WordFault> {
    let stage = match decision {
        "approve" => "approved",
        "refuse" => "refused",
        _ => return Err(WordFault::DecisionInvalid),
    };
    let call = s
        .calls
        .iter()
        .find(|c| c.call_id == call_id && c.stage == "question")
        .ok_or(WordFault::NoQuestion)?;
    // A call of a seat the person did not invite (or of a seat nobody holds any more) answers exactly like no waiting call: nobody learns that
    // another person's seat is waiting. This is checked FIRST, before the digest, the mode or the risk can tell anything.
    let owned = s.invitations.iter().any(|i| {
        i.participant == call.caller
            && standing(i.ended_at) == Standing::Active
            && i.by == proof.person()
    });
    if !owned {
        return Err(WordFault::NoQuestion);
    }
    // The approval names the very call it saw.
    if call.digest != digest {
        return Err(WordFault::DigestMismatch);
    }
    if stage == "approved" {
        // An approval while the guard is stopped would undo the stop for a waiting call; a class no release covers is only ever refused.
        if s.mode != Mode::Open {
            return Err(WordFault::Stopped);
        }
        if !RISKS.contains(&call.risk.as_str()) {
            return Err(WordFault::RiskNotReleasable);
        }
    }
    Ok(Plan {
        writes: vec![Write::SetStage {
            call_id: call_id.to_owned(),
            stage,
        }],
        event: if stage == "approved" {
            "call-approved"
        } else {
            "call-refused"
        },
    })
}
