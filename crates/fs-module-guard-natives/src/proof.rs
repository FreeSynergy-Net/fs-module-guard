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

/// The signed call as the door of the guard hands it over: who claims to act, with which device key, over which message.
#[derive(Clone, Copy, Debug)]
pub struct SignedCall<'a> {
    /// The person (the canonical reference text).
    pub person: &'a str,
    /// The device key that signed.
    pub public_key: &'a str,
    /// The signed bytes: the digest of the call (its capability, arguments and challenge).
    pub message: &'a [u8],
    /// The signature.
    pub signature: &'a [u8],
}

/// The witness that a device of `person` signed the call. Only [`prove`] makes one.
#[derive(Debug)]
pub struct Proven {
    person: String,
    public_key: String,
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
}

/// Checks the signed call against the state of the guard.
///
/// # Errors
/// [`WordFault::ProofMissing`] when the key is not an active device key of the person, or the signature does not verify.
pub fn prove(
    s: &Snapshot,
    check: &dyn DeviceCheck,
    call: &SignedCall<'_>,
) -> Result<Proven, WordFault> {
    let active = s.devices.iter().any(|d| {
        d.person == call.person
            && d.public_key == call.public_key
            && standing(d.ended_at) == Standing::Active
    });
    if !active || !check.verify(call.public_key, call.message, call.signature) {
        return Err(WordFault::ProofMissing);
    }
    Ok(Proven {
        person: call.person.to_owned(),
        public_key: call.public_key.to_owned(),
    })
}
