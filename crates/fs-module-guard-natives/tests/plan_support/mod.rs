#![allow(dead_code)]

//! The shared helpers of the plan rows: a guard with two people, the stand-in device check and one runner per word.
//!
//! Pattern: Table of rows. The stand-in check "signs" a call by repeating its message, so a signature is good for exactly one word, one set of
//! arguments and one challenge.

use fs_module_guard_natives::{
    Device, DeviceCheck, Invitation, IssuedChallenge, Mode, Plan, Release, SignedCall, Snapshot,
    WordFault, Write, call_message, decide, enrol, invite, prove, release, remove_device, revoke,
    revoke_program, set_mode, uninvite,
};

pub const NOW: i64 = 1_794_823_200_000;
pub const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const KEY_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const KEY_C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
pub const ALICE: &str = "person-alice";
pub const BOB: &str = "person-bob";
pub const A: (&str, &str) = (ALICE, KEY_A);
pub const B: (&str, &str) = (BOB, KEY_B);
pub const GUARD: &str = "guard-host-1";
pub const CHALLENGE: &[u8] = b"challenge-0123456789";

/// A stand-in for the ed25519 check: a signature is good when it is the message itself.
pub struct Fake;

impl DeviceCheck for Fake {
    fn verify(&self, _: &str, message: &[u8], signature: &[u8]) -> bool {
        signature == message
    }

    fn is_key(&self, public_key: &str) -> bool {
        !public_key.starts_with("dddd")
    }
}

pub type Who = (&'static str, &'static str);
pub type Seat3<'a> = (&'a str, &'a str, &'a str);

pub fn device(person: &str, key: &str, ended: Option<i64>) -> Device {
    Device {
        person: person.into(),
        public_key: key.into(),
        ended_at: ended,
    }
}

/// A guard with one active device each for Alice (key A) and Bob (key B).
pub fn state() -> Snapshot {
    Snapshot {
        mode: Mode::Open,
        invitations: vec![],
        releases: vec![],
        devices: vec![device(ALICE, KEY_A, None), device(BOB, KEY_B, None)],
        challenges: vec![IssuedChallenge {
            value: CHALLENGE.to_vec(),
            expires_at: NOW + 300_000,
            used: false,
        }],
        stopped_by: None,
        calls: vec![],
    }
}

pub fn invited(seat: &str, by: &str, ended: Option<i64>) -> Invitation {
    Invitation {
        participant: seat.into(),
        by: by.into(),
        ended_at: ended,
    }
}

pub fn released(seat: &str, program: &str, risk: &str, by: &str, ended: Option<i64>) -> Release {
    Release {
        participant: seat.into(),
        program: program.into(),
        risk: risk.into(),
        by: by.into(),
        ended_at: ended,
    }
}

/// A call as the glue builds it: the signature is over the message of THIS word and these arguments.
pub fn call(
    s: &Snapshot,
    who: Who,
    word: &str,
    args: &[(&str, &str)],
    sign_word: &str,
) -> Result<fs_module_guard_natives::Proven, WordFault> {
    let signature = call_message(GUARD, sign_word, args, CHALLENGE);
    prove(
        s,
        &Fake,
        &SignedCall {
            guard: GUARD,
            person: who.0,
            public_key: who.1,
            word,
            args,
            challenge: CHALLENGE,
            signature: &signature,
        },
        NOW,
    )
}

pub fn inv(s: &Snapshot, who: Who, seat: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.invite",
        &[("participant", seat)],
        "guard.invite",
    )?;
    invite(s, &p, seat, NOW)
}

pub fn uninv(s: &Snapshot, who: Who, seat: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.uninvite",
        &[("participant", seat)],
        "guard.uninvite",
    )?;
    uninvite(s, &p, seat, NOW)
}

pub fn args3(w: Seat3<'_>) -> [(&str, &str); 3] {
    [("participant", w.0), ("program", w.1), ("risk", w.2)]
}

pub fn rel(s: &Snapshot, who: Who, w: Seat3<'_>) -> Result<Plan, WordFault> {
    let p = call(s, who, "guard.release", &args3(w), "guard.release")?;
    release(s, &p, w, NOW)
}

pub fn rev(s: &Snapshot, who: Who, w: Seat3<'_>) -> Result<Plan, WordFault> {
    let p = call(s, who, "guard.revoke", &args3(w), "guard.revoke")?;
    revoke(s, &p, w, NOW)
}

pub fn revprog(s: &Snapshot, who: Who, program: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.revoke-program",
        &[("program", program)],
        "guard.revoke-program",
    )?;
    revoke_program(s, &p, program, NOW)
}

pub fn mode(s: &Snapshot, who: Who, to: Mode) -> Result<Plan, WordFault> {
    let word = if to == Mode::Open {
        "guard.reopen"
    } else {
        "guard.stop"
    };
    let p = call(s, who, word, &[], word)?;
    set_mode(s, &p, to)
}

pub fn enr(s: &Snapshot, who: Who, key: &str) -> Result<Plan, WordFault> {
    let p = call(s, who, "guard.enrol", &[("publicKey", key)], "guard.enrol")?;
    enrol(s, &p, &Fake, key)
}

pub fn rmdev(s: &Snapshot, who: Who, key: &str) -> Result<Plan, WordFault> {
    let p = call(
        s,
        who,
        "guard.remove-device",
        &[("publicKey", key)],
        "guard.remove-device",
    )?;
    remove_device(s, &p, key, NOW)
}

pub fn creates(plan: &Plan) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    plan.writes
        .iter()
        .filter_map(|w| match w {
            Write::Create { kind, fields } => Some((*kind, fields.clone())),
            _ => None,
        })
        .collect()
}

pub fn deciding(s: &Snapshot, who: Who, call_id: &str, decision: &str) -> Result<Plan, WordFault> {
    deciding_with(s, who, call_id, decision, "digest-1")
}

/// A decision that names the digest it saw.
pub fn deciding_with(
    s: &Snapshot,
    who: Who,
    call_id: &str,
    decision: &str,
    digest: &str,
) -> Result<Plan, WordFault> {
    let args = [
        ("callId", call_id),
        ("decision", decision),
        ("digest", digest),
    ];
    let p = call(s, who, "guard.decide", &args, "guard.decide")?;
    decide(s, &p, call_id, decision, digest)
}
