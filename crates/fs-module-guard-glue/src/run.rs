//! The one entry of a human-only word: person from the door's stamp, snapshot, proof, plan, ONE unit.
//!
//! Pattern: Facade (one `run` per word call).

use fs_core_door_client::{Verified, WriteGrant};
use fs_core_object_host::{ModuleKey, ObjectHost};
use fs_module_guard_natives::{
    DeviceCheck, Mode, Plan, Proven, SignedCall, Snapshot, WordFault, decide, enrol, invite, prove,
    release, remove_device, revoke, revoke_program, set_mode, uninvite,
};

use crate::person::person_of_stamp;
use crate::read::load;
use crate::write::{guards, to_writes};
use crate::{Actors, GlueFault};
use fs_module_guard_natives::{MIN_CHALLENGE, issue};

/// The guard on one host: the module's key, the check of device signatures and the map of actors.
pub struct Guard<'a> {
    /// The host.
    pub host: &'a ObjectHost,
    /// The key the host gave the guard module when it registered it.
    pub key: &'a ModuleKey,
    /// The ed25519 check.
    pub check: &'a dyn DeviceCheck,
    /// The map between persons and actor records.
    pub actors: &'a dyn Actors,
    /// The id of this guard (its host): it goes into every signed message, so a signature is good on this guard only.
    pub guard_id: &'a str,
    /// The source of the random bytes of a challenge.
    pub entropy: &'a dyn Entropy,
}

/// The source of random bytes (the composition root's: [`OsEntropy`]); never a caller's value.
pub trait Entropy {
    /// `n` random bytes, or `None` when the source failed (the guard then issues nothing).
    fn bytes(&self, n: usize) -> Option<Vec<u8>>;
}

/// The operating system's generator (`getrandom`): the only source a running guard uses. A host that cannot give random bytes stops the guard
/// (a challenge from a weak source would make every signature replayable): no challenge is issued, `guard-entropy-failed`.
#[derive(Clone, Copy, Debug, Default)]
pub struct OsEntropy;

impl Entropy for OsEntropy {
    fn bytes(&self, n: usize) -> Option<Vec<u8>> {
        let mut out = vec![0_u8; n];
        getrandom::fill(&mut out).ok()?;
        Some(out)
    }
}

/// A word call as the person's device signed it.
#[derive(Clone, Copy, Debug)]
pub struct Word<'a> {
    /// The word (`guard.invite`, ...).
    pub name: &'a str,
    /// Its arguments, in the order the word defines.
    pub args: &'a [(&'a str, &'a str)],
    /// The one-time challenge the guard issued.
    pub challenge: &'a [u8],
    /// The device key that signed (64 lower-case hex characters).
    pub public_key: &'a str,
    /// The signature over the message of the word.
    pub signature: &'a [u8],
}

fn arg<'a>(word: &Word<'a>, name: &str) -> Result<&'a str, GlueFault> {
    word.args
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| *v)
        .ok_or(GlueFault::WordUnknown)
}

fn seat3<'a>(word: &Word<'a>) -> Result<(&'a str, &'a str, &'a str), GlueFault> {
    Ok((
        arg(word, "participant")?,
        arg(word, "program")?,
        arg(word, "risk")?,
    ))
}

fn plan_of(
    s: &Snapshot,
    check: &dyn DeviceCheck,
    proof: &Proven,
    word: &Word<'_>,
    now: i64,
) -> Result<Plan, GlueFault> {
    let plan = match word.name {
        "guard.invite" => invite(s, proof, arg(word, "participant")?, now),
        "guard.uninvite" => uninvite(s, proof, arg(word, "participant")?, now),
        "guard.release" => release(s, proof, seat3(word)?, now),
        "guard.revoke" => revoke(s, proof, seat3(word)?, now),
        "guard.revoke-program" => revoke_program(s, proof, arg(word, "program")?, now),
        "guard.stop" => set_mode(s, proof, Mode::Stopped),
        "guard.reopen" => set_mode(s, proof, Mode::Open),
        "guard.decide" => decide(
            s,
            proof,
            arg(word, "callId")?,
            arg(word, "decision")?,
            arg(word, "digest")?,
        ),
        "guard.enrol" => enrol(s, proof, check, arg(word, "publicKey")?),
        "guard.remove-device" => remove_device(s, proof, arg(word, "publicKey")?, now),
        _ => return Err(GlueFault::WordUnknown),
    };
    plan.map_err(WordFault::into)
}

impl Guard<'_> {
    /// Runs one word of the guard for the person of `human`, through the module seat `seat`. Everything the word writes, the challenge row and
    /// the log row land in ONE unit: a taken challenge (a replay, also under two calls at once) or a record that moved since the read refuses the
    /// whole word and writes nothing.
    ///
    /// # Errors
    /// [`GlueFault`]: the person is no person's own hand, the seat acts for another person, the proof, the plan, or the host refused.
    pub async fn run(
        &self,
        human: &Verified,
        seat: &Verified,
        grant: &WriteGrant<'_>,
        word: &Word<'_>,
        now: i64,
    ) -> Result<&'static str, GlueFault> {
        let person = person_of_stamp(human)?;
        if seat.stamp().principal().canonical() != person {
            return Err(GlueFault::SeatMismatch);
        }
        let loaded = load(self.host, self.key, seat, self.actors).await?;
        let proof = prove(
            &loaded.snapshot,
            self.check,
            &SignedCall {
                guard: self.guard_id,
                person: &person,
                public_key: word.public_key,
                word: word.name,
                args: word.args,
                challenge: word.challenge,
                signature: word.signature,
            },
            now,
        )?;
        let plan = plan_of(&loaded.snapshot, self.check, &proof, word, now)?;
        let mut writes = guards(&loaded.records, self.actors, &person, word)?;
        writes.extend(to_writes(
            &plan,
            &loaded.records,
            self.actors,
            &person,
            now,
        )?);
        self.host.module_unit(self.key, &writes, grant, now).await?;
        Ok(plan.event)
    }

    /// Issues one challenge to the person of `human`: the value the person's device signs a call over. It is the guard's own random value,
    /// kept until it expires, and at most a few are open at once.
    ///
    /// # Errors
    /// [`GlueFault`]: not a person's own hand, a seat of another person, too many open challenges, or the host refused.
    pub async fn issue_challenge(
        &self,
        human: &Verified,
        seat: &Verified,
        grant: &WriteGrant<'_>,
        now: i64,
    ) -> Result<Vec<u8>, GlueFault> {
        let person = person_of_stamp(human)?;
        if seat.stamp().principal().canonical() != person {
            return Err(GlueFault::SeatMismatch);
        }
        let loaded = load(self.host, self.key, seat, self.actors).await?;
        let value = self
            .entropy
            .bytes(MIN_CHALLENGE)
            .ok_or(GlueFault::EntropyFailed)?;
        let plan = issue(&loaded.snapshot, value.clone(), now)?;
        let writes = to_writes(&plan, &loaded.records, self.actors, &person, now)?;
        self.host.module_unit(self.key, &writes, grant, now).await?;
        Ok(value)
    }
}
