//! The challenge the guard issues: the one-time value a device signs a call over, with an expiry minutes ahead and a bound on how many a person holds.
//!
//! Pattern: Command planner (see `plan.rs`); the value comes from the glue's entropy, never from a caller.

use crate::plan_types::{Plan, Snapshot, WordFault, Write};
use crate::proof::MIN_CHALLENGE;

/// How long an issued challenge counts, in milliseconds (five minutes).
pub const CHALLENGE_TTL_MS: i64 = 300_000;

/// How many open (unused, not expired) challenges one person holds at most.
pub const MAX_OPEN_CHALLENGES: usize = 8;

/// `issue`: a new challenge for the person of the snapshot.
///
/// # Errors
/// [`WordFault::ChallengeShort`] for a value under the minimum, [`WordFault::ChallengeLimit`] when the person holds too many open challenges.
pub fn issue(s: &Snapshot, value: Vec<u8>, now: i64) -> Result<Plan, WordFault> {
    if value.len() < MIN_CHALLENGE {
        return Err(WordFault::ChallengeShort);
    }
    let open = s
        .challenges
        .iter()
        .filter(|c| !c.used && now < c.expires_at)
        .count();
    if open >= MAX_OPEN_CHALLENGES {
        return Err(WordFault::ChallengeLimit);
    }
    Ok(Plan {
        writes: vec![Write::IssueChallenge {
            value,
            expires_at: now + CHALLENGE_TTL_MS,
        }],
        event: "challenge-issued",
    })
}
