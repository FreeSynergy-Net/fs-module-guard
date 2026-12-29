//! The word `decide`: the person who invited an AI seat answers one waiting question of that seat.
//!
//! Pattern: Command planner (see `plan.rs`).

use crate::plan_types::{Plan, RISKS, Snapshot, WordFault, Write};
use crate::proof::Proven;
use crate::{Mode, Standing, standing};

/// `decide`: the person who invited the AI seat answers the question of one call of that seat, once: `approve` or `refuse`.
///
/// # Errors
/// [`WordFault::DecisionInvalid`], [`WordFault::NoQuestion`] (no such call, or it left the stage `question`), [`WordFault::NotInvited`] (the
/// seat holds no active invitation), [`WordFault::NotYours`] (another person invited the seat).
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
    let invitation = s
        .invitations
        .iter()
        .find(|i| i.participant == call.caller && standing(i.ended_at) == Standing::Active)
        .ok_or(WordFault::NotInvited)?;
    if invitation.by != proof.person() {
        return Err(WordFault::NotYours);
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
