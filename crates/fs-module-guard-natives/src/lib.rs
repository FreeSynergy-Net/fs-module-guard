//! The pure natives of the guard module: when a record counts, how an ending is made once, how the mode is read.
//!
//! Pattern: Specification (one reader for "does this record count") + State (the mode, fail closed) - no host, no clock, no store: the words of the
//! module call these before they write, so every decision reads ended records the same way and the rows can pin it without a host.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod ending;
mod mode;

pub use ending::{EndFault, Standing, end, standing};
pub use mode::{Mode, read_mode};
