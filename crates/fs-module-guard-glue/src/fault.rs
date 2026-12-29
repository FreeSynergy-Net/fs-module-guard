//! Why the glue refuses: a plan's refusal, or the host's, each with a stable code.
//!
//! Pattern: Value Object - a closed list of reasons with stable codes.

use fs_module_guard_natives::WordFault;

/// A refusal of a guard word.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GlueFault {
    /// The plan refused.
    Plan(WordFault),
    /// The call is not a person's own hand at the door (a run, an AI seat, a machine or a delegated stamp).
    NotPerson,
    /// The seat call acts for another person than the call of the word.
    SeatMismatch,
    /// The word is not one the guard knows, or an argument is missing.
    WordUnknown,
    /// A person has no actor record, or an actor record has no person: the words cannot name them.
    ActorUnknown,
    /// The source of random bytes failed: no challenge is issued.
    EntropyFailed,
    /// The state changed between the read and the write (a revision moved): the call may be repeated with a new challenge.
    Changed,
    /// The host refused for another reason (its code).
    Host(String),
}

impl GlueFault {
    /// The stable code of the refusal.
    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Self::Plan(fault) => fault.code(),
            Self::NotPerson => "guard-not-person",
            Self::SeatMismatch => "guard-seat-mismatch",
            Self::WordUnknown => "guard-word-unknown",
            Self::ActorUnknown => "guard-actor-unknown",
            Self::Changed => "guard-changed",
            Self::EntropyFailed => "guard-entropy-failed",
            Self::Host(code) => code.as_str(),
        }
    }
}

impl From<WordFault> for GlueFault {
    fn from(fault: WordFault) -> Self {
        Self::Plan(fault)
    }
}

impl From<fs_core_object_host::Refusal> for GlueFault {
    fn from(refusal: fs_core_object_host::Refusal) -> Self {
        match refusal.code() {
            "changed" => Self::Changed,
            // A taken unique value (the active seat of another invite, the first mode record, a challenge) means another call won: repeat.
            "value-taken" => Self::Changed,
            other => Self::Host(other.to_owned()),
        }
    }
}
