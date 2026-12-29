//! The proof that a device of a person signed this very call: the one way to a [`Proven`], and the one place the plans take the acting person from.
//!
//! Pattern: Sealed witness - `Proven` has private fields and no public constructor; [`prove`] makes one only when the key is an ACTIVE device key
//! of the named person in the snapshot AND the injected [`DeviceCheck`] verifies the signature over the call. A plan takes its person from the
//! witness, so a proof of A's device cannot plan anything for B.

use crate::Standing;
use crate::plan_types::{Snapshot, WordFault};
use crate::standing;

/// The check of an ed25519 signature, injected by the glue (the crypto crate is the glue's, so the plans stay pure).
pub trait DeviceCheck {
    /// Whether `signature` is the signature of `message` under the public key `public_key` (64 lower-case hex characters).
    fn verify(&self, public_key: &str, message: &[u8], signature: &[u8]) -> bool;

    /// Whether `public_key` decodes to a point of the curve (a key that can never verify is refused at enrol).
    fn is_key(&self, public_key: &str) -> bool;
}

/// The first part of every signed message: a signature that a device made for another protocol never counts as a guard call.
pub const DOMAIN: &str = "fs-guard-call-v1";

/// The shortest challenge the guard takes (a one-time value that cannot be guessed).
pub const MIN_CHALLENGE: usize = 16;

/// The bytes a device signs for ONE call: the id of this guard (so a signature is good on no other server), the word, its arguments and a one-time challenge, each part prefixed with its length so no two
/// calls share bytes. The glue never takes the message from the caller: it builds it with this function from what it parsed.
#[must_use]
pub fn call_message(guard: &str, word: &str, args: &[(&str, &str)], challenge: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut part = |bytes: &[u8]| {
        out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(bytes);
    };
    part(DOMAIN.as_bytes());
    part(guard.as_bytes());
    part(word.as_bytes());
    for (name, value) in args {
        part(name.as_bytes());
        part(value.as_bytes());
    }
    part(challenge);
    out
}

/// The signed call as the glue hands it over: who the DOOR says acts, with which device key, which word and arguments, which challenge.
#[derive(Clone, Copy, Debug)]
pub struct SignedCall<'a> {
    /// The id of THIS guard (its host); a signature made for another guard never counts here.
    pub guard: &'a str,
    /// The person of the door's stamp (never a claim of the caller).
    pub person: &'a str,
    /// The device key that signed.
    pub public_key: &'a str,
    /// The word.
    pub word: &'a str,
    /// Its arguments, in the order the word defines.
    pub args: &'a [(&'a str, &'a str)],
    /// The one-time challenge the guard issued.
    pub challenge: &'a [u8],
    /// The signature over [`call_message`].
    pub signature: &'a [u8],
}

/// The witness that a device of `person` signed the call. Only [`prove`] makes one.
#[derive(Debug)]
pub struct Proven {
    guard: String,
    person: String,
    public_key: String,
    message: Vec<u8>,
    challenge: Vec<u8>,
}

impl Proven {
    /// The person whose device signed.
    #[must_use]
    pub fn person(&self) -> &str {
        &self.person
    }

    /// The device key that signed.
    #[must_use]
    pub fn public_key(&self) -> &str {
        &self.public_key
    }

    /// The one-time challenge of the call.
    #[must_use]
    pub fn challenge(&self) -> &[u8] {
        &self.challenge
    }

    /// Whether the witness was made for exactly this word with exactly these arguments.
    ///
    /// # Errors
    /// [`WordFault::WrongCall`] for another word or other arguments.
    pub fn require(&self, word: &str, args: &[(&str, &str)]) -> Result<(), WordFault> {
        if call_message(&self.guard, word, args, &self.challenge) == self.message {
            Ok(())
        } else {
            Err(WordFault::WrongCall)
        }
    }
}

/// Checks the signed call against the state of the guard.
///
/// # Errors
/// [`WordFault::ChallengeShort`], [`WordFault::ChallengeUnknown`], [`WordFault::ChallengeUsed`], [`WordFault::ChallengeExpired`], and
/// [`WordFault::ProofMissing`] when the key is not an active device key of the person, or the signature does not verify.
pub fn prove(
    s: &Snapshot,
    check: &dyn DeviceCheck,
    call: &SignedCall<'_>,
    now: i64,
) -> Result<Proven, WordFault> {
    let active = s.devices.iter().any(|d| {
        d.person == call.person
            && d.public_key == call.public_key
            && standing(d.ended_at) == Standing::Active
    });
    if call.challenge.len() < MIN_CHALLENGE {
        return Err(WordFault::ChallengeShort);
    }
    // Only a challenge the guard issued, not expired and not used, is good: a call signed once cannot be kept and used later.
    let issued = s
        .challenges
        .iter()
        .find(|c| c.value == call.challenge)
        .ok_or(WordFault::ChallengeUnknown)?;
    if issued.used {
        return Err(WordFault::ChallengeUsed);
    }
    if now >= issued.expires_at {
        return Err(WordFault::ChallengeExpired);
    }
    let message = call_message(call.guard, call.word, call.args, call.challenge);
    if !active || !check.verify(call.public_key, &message, call.signature) {
        return Err(WordFault::ProofMissing);
    }
    Ok(Proven {
        guard: call.guard.to_owned(),
        person: call.person.to_owned(),
        public_key: call.public_key.to_owned(),
        message,
        challenge: call.challenge.to_vec(),
    })
}
