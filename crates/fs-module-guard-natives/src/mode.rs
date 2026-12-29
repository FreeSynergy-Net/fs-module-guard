//! The mode of the guard: running or stopped, read fail closed.
//!
//! Pattern: State with a closed default - only the exact word `open` means running; a missing record, an unreadable store or any other word reads as stopped.

/// Whether AI participants are let through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The guard is open: invited participants go through release and brake.
    Open,
    /// Every AI participant is refused.
    Stopped,
}

/// The mode from the stored word (None = no record or an unreadable store).
#[must_use]
pub fn read_mode(word: Option<&str>) -> Mode {
    match word {
        Some("open") => Mode::Open,
        _ => Mode::Stopped,
    }
}
