//! The types of the plan of a word: what a human-only word of the guard WRITES, decided from a snapshot of the guard's state, with no host, no store and no clock.
//!
//! Pattern: Value objects - the snapshot a word reads, the plan it answers and the closed refusals; the functions are in `plan.rs`.

use crate::Mode;

/// What a person asks of the guard: the one risk classes a person may release.
pub const RISKS: [&str; 2] = ["reads-only", "changes"];

/// One invitation as the plan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    /// The AI seat.
    pub participant: String,
    /// The person who invited the seat (the canonical reference text): only they decide about the seat.
    pub by: String,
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
    /// The person who released it: only they take it back.
    pub by: String,
    /// `endedAt`, if any.
    pub ended_at: Option<i64>,
}

/// One AI call that waits for, or has had, a decision, as the plan reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardCall {
    /// The id of the call.
    pub call_id: String,
    /// The AI seat that made the call.
    pub caller: String,
    /// Where the call stands (`question`, `approved`, `refused`, ...).
    pub stage: String,
    /// The risk class of the call; a person approves only a class they could release.
    pub risk: String,
    /// The digest of the call's capability and arguments, fixed once the call reaches the question; an approval names it.
    pub digest: String,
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
    /// The person who stopped the guard (the mode record's `by`), if the mode is stopped by a person's word.
    pub stopped_by: Option<String>,
    /// The AI calls the guard holds.
    pub calls: Vec<GuardCall>,
    /// The challenges the guard issued to this person, used and expired ones included.
    pub challenges: Vec<IssuedChallenge>,
}

/// One challenge the guard issued: a signed call is good only over a challenge that was issued, is not expired and was not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuedChallenge {
    /// The bytes (at least 16, random).
    pub value: Vec<u8>,
    /// When it stops counting (milliseconds); a value that cannot be read counts as expired.
    pub expires_at: i64,
    /// Whether a plan consumed it.
    pub used: bool,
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
    /// The stage of the call `call_id` (a question becomes approved or refused, ONCE: the glue applies it as an update under the revision it read,
    /// in the same write unit, so a call that already left the question is refused as changed).
    SetStage {
        /// The id of the call.
        call_id: String,
        /// The new stage.
        stage: &'static str,
    },
    /// The mode record: the new mode and the person who set it.
    SetMode(Mode, String),
    /// A new challenge, issued to the person: kept until `expires_at`.
    IssueChallenge {
        /// The bytes.
        value: Vec<u8>,
        /// When it stops counting.
        expires_at: i64,
    },
    /// The challenge of the call is consumed: set in the same unit as the other writes, under the revision read, so a replay finds it used.
    UseChallenge(Vec<u8>),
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
    /// No proof of a device of this person: the key is no active device of the person, or the signature does not verify.
    ProofMissing,
    /// The challenge of the signed call was used before: a replay.
    ChallengeUsed,
    /// The challenge was never issued to this person.
    ChallengeUnknown,
    /// The challenge is expired.
    ChallengeExpired,
    /// The person holds too many open challenges.
    ChallengeLimit,
    /// The challenge is shorter than the guard takes.
    ChallengeShort,
    /// The proof was made for another word or other arguments.
    WrongCall,
    /// The seat is invited already.
    AlreadyInvited,
    /// The seat holds no invitation.
    NotInvited,
    /// No call of this id waits for a decision.
    NoQuestion,
    /// The decision is neither `approve` nor `refuse`.
    DecisionInvalid,
    /// The risk class of the call is one that no release may cover: it can only be refused.
    RiskNotReleasable,
    /// The approval names another digest than the call holds.
    DigestMismatch,
    /// The record belongs to another person's decision: only the person who invited a seat or released a risk decides about it.
    NotYours,
    /// A risk class a person may not release.
    RiskInvalid,
    /// A seat name that is empty, longer than 64 characters or holds a character other than a letter, a digit, `-`, `_` or `.` (so it never equals the tag `ended:<id>` that marks an ended invitation).
    ParticipantInvalid,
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
    /// The device key is known: enrolled already, or enrolled once and ended (an ended key never comes back).
    KeyKnown,
    /// No such device key.
    KeyUnknown,
    /// The last device may not be removed (recovery is the way back in).
    LastDevice,
}

impl WordFault {
    /// The stable code of the refusal.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ProofMissing => "guard-proof-missing",
            Self::ChallengeUsed => "guard-challenge-used",
            Self::ChallengeUnknown => "guard-challenge-unknown",
            Self::ChallengeExpired => "guard-challenge-expired",
            Self::ChallengeLimit => "guard-challenge-limit",
            Self::ChallengeShort => "guard-challenge-short",
            Self::WrongCall => "guard-proof-other-call",
            Self::AlreadyInvited => "guard-already-invited",
            Self::NotInvited => "guard-not-invited",
            Self::NoQuestion => "guard-no-question",
            Self::DecisionInvalid => "guard-decision-invalid",
            Self::RiskNotReleasable => "guard-risk-not-releasable",
            Self::DigestMismatch => "guard-digest-mismatch",
            Self::NotYours => "guard-not-yours",
            Self::RiskInvalid => "guard-risk-invalid",
            Self::ParticipantInvalid => "guard-participant-invalid",
            Self::Stopped => "guard-stopped",
            Self::AlreadyReleased => "guard-already-released",
            Self::NotReleased => "guard-not-released",
            Self::ModeUnchanged => "guard-mode-unchanged",
            Self::KeyInvalid => "guard-key-invalid",
            Self::KeyKnown => "guard-key-known",
            Self::KeyUnknown => "guard-key-unknown",
            Self::LastDevice => "guard-last-device",
        }
    }
}

/// The most characters of a seat name.
pub(crate) const MOST_SEAT_NAME_CHARS: usize = 64;

/// A seat name is 1 to [`MOST_SEAT_NAME_CHARS`] ASCII letters, digits, `-`, `_` or `.`.
pub(crate) fn seat_name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MOST_SEAT_NAME_CHARS
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}
