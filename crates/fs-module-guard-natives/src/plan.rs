//! The words of the guard as pure functions from (snapshot, arguments, now, proof) to a [`Plan`] or a closed refusal; the module's thin glue applies
//! the plan through the host's module words in ONE step. The rows pin every decision without a host, a store or a clock.
//!
//! Pattern: Command planner.

use crate::plan_types::{Device, Plan, Proven, RISKS, Release, Snapshot, WordFault, Write};
use crate::{Mode, Standing, end, standing};

fn counts(ended_at: Option<i64>) -> bool {
    standing(ended_at) == Standing::Active
}

fn ending(kind: &'static str, select: Vec<(&'static str, String)>, now: i64) -> Write {
    // Only a record that counts is ended, so the once-only ending cannot fail here.
    let at = end(None, now).unwrap_or(now);
    Write::End { kind, select, at }
}

fn release_select(r: &Release) -> Vec<(&'static str, String)> {
    vec![
        ("participant", r.participant.clone()),
        ("program", r.program.clone()),
        ("risk", r.risk.clone()),
    ]
}

fn key_ok(key: &str) -> bool {
    key.len() == 64
        && key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `invite`: a person invites an AI seat; one active invitation per seat.
///
/// # Errors
/// [`WordFault::AlreadyInvited`].
pub fn invite(
    s: &Snapshot,
    _: &Proven,
    participant: &str,
    by: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    if s.invitations
        .iter()
        .any(|i| i.participant == participant && counts(i.ended_at))
    {
        return Err(WordFault::AlreadyInvited);
    }
    let fields = vec![
        ("participant", participant.to_owned()),
        ("by", by.to_owned()),
        ("at", now.to_string()),
    ];
    Ok(Plan {
        writes: vec![Write::Create {
            kind: "invitation",
            fields,
        }],
        event: "invited",
    })
}

/// `uninvite`: ends the invitation and every release of the seat, in one plan (a seat not invited holds no release).
///
/// # Errors
/// [`WordFault::NotInvited`].
pub fn uninvite(s: &Snapshot, _: &Proven, participant: &str, now: i64) -> Result<Plan, WordFault> {
    if !s
        .invitations
        .iter()
        .any(|i| i.participant == participant && counts(i.ended_at))
    {
        return Err(WordFault::NotInvited);
    }
    let mut writes = vec![ending(
        "invitation",
        vec![("participant", participant.to_owned())],
        now,
    )];
    for r in s
        .releases
        .iter()
        .filter(|r| r.participant == participant && counts(r.ended_at))
    {
        writes.push(ending("release", release_select(r), now));
    }
    Ok(Plan {
        writes,
        event: "uninvited",
    })
}

/// `release`: one risk class of one program for an invited seat, while the guard is open.
///
/// # Errors
/// [`WordFault::Stopped`], [`WordFault::RiskInvalid`], [`WordFault::NotInvited`], [`WordFault::AlreadyReleased`].
pub fn release(
    s: &Snapshot,
    _: &Proven,
    who: (&str, &str, &str),
    by: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    let (participant, program, risk) = who;
    if s.mode != Mode::Open {
        return Err(WordFault::Stopped);
    }
    if !RISKS.contains(&risk) {
        return Err(WordFault::RiskInvalid);
    }
    if !s
        .invitations
        .iter()
        .any(|i| i.participant == participant && counts(i.ended_at))
    {
        return Err(WordFault::NotInvited);
    }
    if s.releases.iter().any(|r| {
        r.participant == participant && r.program == program && r.risk == risk && counts(r.ended_at)
    }) {
        return Err(WordFault::AlreadyReleased);
    }
    let fields = vec![
        ("participant", participant.to_owned()),
        ("program", program.to_owned()),
        ("risk", risk.to_owned()),
        ("by", by.to_owned()),
        ("at", now.to_string()),
    ];
    Ok(Plan {
        writes: vec![Write::Create {
            kind: "release",
            fields,
        }],
        event: "released",
    })
}

/// `revoke`: ends one release.
///
/// # Errors
/// [`WordFault::NotReleased`].
pub fn revoke(
    s: &Snapshot,
    _: &Proven,
    who: (&str, &str, &str),
    now: i64,
) -> Result<Plan, WordFault> {
    let hit = s.releases.iter().find(|r| {
        (r.participant.as_str(), r.program.as_str(), r.risk.as_str()) == who && counts(r.ended_at)
    });
    let r = hit.ok_or(WordFault::NotReleased)?;
    Ok(Plan {
        writes: vec![ending("release", release_select(r), now)],
        event: "revoked",
    })
}

/// `revoke-program`: ends every active release of a program, whoever holds it.
///
/// # Errors
/// [`WordFault::NotReleased`] when nobody holds one.
pub fn revoke_program(
    s: &Snapshot,
    _: &Proven,
    program: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    let writes: Vec<Write> = s
        .releases
        .iter()
        .filter(|r| r.program == program && counts(r.ended_at))
        .map(|r| ending("release", release_select(r), now))
        .collect();
    if writes.is_empty() {
        return Err(WordFault::NotReleased);
    }
    Ok(Plan {
        writes,
        event: "program-revoked",
    })
}

/// `stop` (to [`Mode::Stopped`]) and `reopen` (to [`Mode::Open`]).
///
/// # Errors
/// [`WordFault::ModeUnchanged`].
pub fn set_mode(s: &Snapshot, _: &Proven, to: Mode) -> Result<Plan, WordFault> {
    if s.mode == to {
        return Err(WordFault::ModeUnchanged);
    }
    let event = if to == Mode::Open {
        "reopened"
    } else {
        "stopped"
    };
    Ok(Plan {
        writes: vec![Write::SetMode(to)],
        event,
    })
}

/// `enrol`: a person adds a device key; the key must be new.
///
/// # Errors
/// [`WordFault::KeyInvalid`], [`WordFault::KeyKnown`].
pub fn enrol(s: &Snapshot, _: &Proven, person: &str, key: &str) -> Result<Plan, WordFault> {
    if !key_ok(key) {
        return Err(WordFault::KeyInvalid);
    }
    if s.devices
        .iter()
        .any(|d| d.public_key == key && counts(d.ended_at))
    {
        return Err(WordFault::KeyKnown);
    }
    let fields = vec![
        ("person", person.to_owned()),
        ("key-type", "ed25519".to_owned()),
        ("public-key", key.to_owned()),
    ];
    Ok(Plan {
        writes: vec![Write::Create {
            kind: "device-key",
            fields,
        }],
        event: "enrolled",
    })
}

/// `remove-device`: ends one key of the person, never the last one.
///
/// # Errors
/// [`WordFault::KeyUnknown`], [`WordFault::LastDevice`].
pub fn remove_device(
    s: &Snapshot,
    _: &Proven,
    person: &str,
    key: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    let mine = |d: &&Device| d.person == person && counts(d.ended_at);
    if !s.devices.iter().filter(mine).any(|d| d.public_key == key) {
        return Err(WordFault::KeyUnknown);
    }
    if s.devices.iter().filter(mine).count() < 2 {
        return Err(WordFault::LastDevice);
    }
    Ok(Plan {
        writes: vec![ending(
            "device-key",
            vec![
                ("person", person.to_owned()),
                ("public-key", key.to_owned()),
            ],
            now,
        )],
        event: "device-removed",
    })
}

/// `recover`: a person with no device enrols a new one (the proof is the recovery the platform made, checked by the glue).
///
/// # Errors
/// [`WordFault::HasDevice`], [`WordFault::KeyInvalid`].
pub fn recover(s: &Snapshot, p: &Proven, person: &str, key: &str) -> Result<Plan, WordFault> {
    if s.devices
        .iter()
        .any(|d| d.person == person && counts(d.ended_at))
    {
        return Err(WordFault::HasDevice);
    }
    let mut plan = enrol(s, p, person, key)?;
    plan.event = "recovered";
    Ok(plan)
}
