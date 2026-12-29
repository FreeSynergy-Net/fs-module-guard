//! The types of the plan of a word: what a human-only word of the guard WRITES, decided from a snapshot of the guard's state, with no host, no store and no clock.
//!
//! Pattern: Value objects - the snapshot a word reads, the plan it answers and the closed refusals; the functions are in `plan.rs`.

use crate::Mode;

/// What a person asks of the guard: the one risk classes a person may release.
pub const RISKS: [&str; 2] = ["reads-only", "changes"];

/// The proof that a device of the person signed this very call. Only [`Proven::after_check`] makes one: a word cannot be planned without it.
#[derive(Debug)]
pub struct Proven(());

impl Proven {
    /// The witness of a device check that came out `verified`.
    ///
    /// # Errors
    /// [`WordFault::ProofMissing`] when the check did not verify.
    pub const fn after_check(verified: bool) -> Result<Self, WordFault> {
        if verified {
            Ok(Self(()))
        } else {
            Err(WordFault::ProofMissing)
        }
    }
}

/// One invitation as the plan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    /// The AI seat.
    pub participant: String,
    /// `endedAt`, if any.
    pub ended_at: Option<i64>,
}

/// One release as the plan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The AI seat.
    pub participant: String,
    /// The program.
    pub program: String,
    /// The released risk class.
    pub risk: String,
    /// `endedAt`, if any.
    pub ended_at: Option<i64>,
}

/// One device key as the plan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// The person (the canonical reference text).
    pub person: String,
    /// The public key, 64 lower-case hex characters.
    pub public_key: String,
    /// `endedAt`, if any.
    pub ended_at: Option<i64>,
}

/// The state of the guard that the words read.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The mode, read fail closed.
    pub mode: Mode,
    /// Every invitation, ended ones included.
    pub invitations: Vec<Invitation>,
    /// Every release, ended ones included.
    pub releases: Vec<Release>,
    /// Every device key, ended ones included.
    pub devices: Vec<Device>,
}

/// One write of a plan, to be applied by the glue through the host's module words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    /// A new record of the kind, with these fields (text, as the host takes them).
    Create {
        /// The kind key.
        kind: &'static str,
        /// The fields, kebab-named.
        fields: Vec<(&'static str, String)>,
    },
    /// The ending of the one active record of the kind whose fields hold these values: `endedAt` set once.
    End {
        /// The kind key.
        kind: &'static str,
        /// The fields (kebab-named) that pick the record.
        select: Vec<(&'static str, String)>,
        /// The value of `endedAt`.
        at: i64,
    },
    /// The mode record.
    SetMode(Mode),
}

/// What a word does: its writes and the event it leaves in the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The writes, in order.
    pub writes: Vec<Write>,
    /// The log event word.
    pub event: &'static str,
}

/// Why a word is refused: a closed list, each with a stable code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WordFault {
    /// No device proof.
    ProofMissing,
    /// The seat is invited already.
    AlreadyInvited,
    /// The seat holds no invitation.
    NotInvited,
    /// A risk class a person may not release.
    RiskInvalid,
    /// The guard is stopped.
    Stopped,
    /// The very release exists already.
    AlreadyReleased,
    /// No such release.
    NotReleased,
    /// The mode is the wanted one already.
    ModeUnchanged,
    /// A device key that is not 64 lower-case hex characters.
    KeyInvalid,
    /// The device key is enrolled already.
    KeyKnown,
    /// No such device key.
    KeyUnknown,
    /// The last device may not be removed (recovery is the way back in).
    LastDevice,
    /// The person has a device; recovery is only for a person with none.
    HasDevice,
}

impl WordFault {
    /// The stable code of the refusal.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ProofMissing => "guard-proof-missing",
            Self::AlreadyInvited => "guard-already-invited",
            Self::NotInvited => "guard-not-invited",
            Self::RiskInvalid => "guard-risk-invalid",
            Self::Stopped => "guard-stopped",
            Self::AlreadyReleased => "guard-already-released",
            Self::NotReleased => "guard-not-released",
            Self::ModeUnchanged => "guard-mode-unchanged",
            Self::KeyInvalid => "guard-key-invalid",
            Self::KeyKnown => "guard-key-known",
            Self::KeyUnknown => "guard-key-unknown",
            Self::LastDevice => "guard-last-device",
            Self::HasDevice => "guard-has-device",
        }
    }
}
