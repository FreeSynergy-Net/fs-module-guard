//! A record that was ended counts as absent: the ONE reader and the ONE way to end.
//!
//! Pattern: Specification - `standing` is the only place that says whether an invitation, a release or a device key counts; every decision of the guard
//! asks it. `end` answers the value of `endedAt` for a record that is still active, and refuses a second end with a closed word.

/// Whether a record counts for a decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// No `endedAt`: the record counts.
    Active,
    /// `endedAt` is set: the record counts as absent, at once.
    Ended,
}

/// The standing of a record from its `endedAt` (None = never ended). An unreadable value is read by the caller as `Some(_)` (fail closed).
#[must_use]
pub const fn standing(ended_at: Option<i64>) -> Standing {
    match ended_at {
        None => Standing::Active,
        Some(_) => Standing::Ended,
    }
}

/// Why an ending is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EndFault {
    /// The record was ended before: `endedAt` is set once and never cleared or moved.
    AlreadyEnded,
}

impl EndFault {
    /// The stable code of the refusal.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::AlreadyEnded => "guard-already-ended",
        }
    }
}

/// The value of `endedAt` to write for a record whose current `endedAt` is `current`, at `now` (host clock, milliseconds).
///
/// # Errors
/// [`EndFault::AlreadyEnded`] when the record is already ended.
pub const fn end(current: Option<i64>, now: i64) -> Result<i64, EndFault> {
    match standing(current) {
        Standing::Active => Ok(now),
        Standing::Ended => Err(EndFault::AlreadyEnded),
    }
}
