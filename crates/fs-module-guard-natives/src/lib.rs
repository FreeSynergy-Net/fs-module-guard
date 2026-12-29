//! The pure natives of the guard module: when a record counts, how an ending is made once, how the mode is read.
//!
//! Pattern: Specification (one reader for "does this record count") + State (the mode, fail closed) - no host, no clock, no store: the words of the
//! module call these before they write, so every decision reads ended records the same way and the rows can pin it without a host.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod challenge;
mod ending;
mod mode;
mod plan;
mod plan_bound;
mod plan_decide;
mod plan_types;
mod proof;

pub use challenge::{CHALLENGE_TTL_MS, MAX_OPEN_CHALLENGES, issue};
pub use ending::{EndFault, Standing, end, standing};
pub use mode::{Mode, read_mode};
pub use plan_bound::{
    decide, enrol, invite, release, remove_device, revoke, revoke_program, set_mode, uninvite,
};
pub use plan_types::{
    Device, GuardCall, Invitation, IssuedChallenge, Plan, RISKS, Release, Snapshot, WordFault,
    Write,
};
pub use proof::{DOMAIN, DeviceCheck, MIN_CHALLENGE, Proven, SignedCall, call_message, prove};
