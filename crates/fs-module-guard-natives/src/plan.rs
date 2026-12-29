//! The words of the guard as pure functions from (snapshot, arguments, now, proof) to a [`Plan`] or a closed refusal; the module's thin glue applies
//! the plan through the host's module words in ONE step. The rows pin every decision without a host, a store or a clock.
//!
//! Pattern: Command planner.

use crate::plan_types::{Device, Plan, RISKS, Release, Snapshot, WordFault, Write, seat_name_ok};
use crate::proof::{DeviceCheck, Proven};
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
/// [`WordFault::ParticipantInvalid`], [`WordFault::AlreadyInvited`].
pub(crate) fn invite(
    s: &Snapshot,
    proof: &Proven,
    participant: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    // The seat name is the unique key of the active invitation; an ended invitation holds `ended:<id>`, which no seat name may equal. An allow
    // list (letters, digits, `-`, `_`, `.`) and a length bound keep every other character out of the key.
    if !seat_name_ok(participant) {
        return Err(WordFault::ParticipantInvalid);
    }
    if s.invitations
        .iter()
        .any(|i| i.participant == participant && counts(i.ended_at))
    {
        return Err(WordFault::AlreadyInvited);
    }
    // `active-seat` is the unique key of the ACTIVE invitation of a seat: two invites at once cannot both commit; the ending replaces it by a tag
    // that no seat can equal (the glue writes `ended:<id>`).
    let fields = vec![
        ("participant", participant.to_owned()),
        ("by", proof.person().to_owned()),
        ("at", now.to_string()),
        ("active-seat", participant.to_owned()),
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
pub(crate) fn uninvite(
    s: &Snapshot,
    proof: &Proven,
    participant: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    let invitation = s
        .invitations
        .iter()
        .find(|i| i.participant == participant && counts(i.ended_at))
        .ok_or(WordFault::NotInvited)?;
    if invitation.by != proof.person() {
        return Err(WordFault::NotYours);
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
pub(crate) fn release(
    s: &Snapshot,
    proof: &Proven,
    who: (&str, &str, &str),
    now: i64,
) -> Result<Plan, WordFault> {
    let (participant, program, risk) = who;
    if s.mode != Mode::Open {
        return Err(WordFault::Stopped);
    }
    if !RISKS.contains(&risk) {
        return Err(WordFault::RiskInvalid);
    }
    let invitation = s
        .invitations
        .iter()
        .find(|i| i.participant == participant && counts(i.ended_at))
        .ok_or(WordFault::NotInvited)?;
    if invitation.by != proof.person() {
        return Err(WordFault::NotYours);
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
        ("by", proof.person().to_owned()),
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
pub(crate) fn revoke(
    s: &Snapshot,
    proof: &Proven,
    who: (&str, &str, &str),
    now: i64,
) -> Result<Plan, WordFault> {
    let hit = s.releases.iter().find(|r| {
        (r.participant.as_str(), r.program.as_str(), r.risk.as_str()) == who && counts(r.ended_at)
    });
    let r = hit.ok_or(WordFault::NotReleased)?;
    if r.by != proof.person() {
        return Err(WordFault::NotYours);
    }
    Ok(Plan {
        writes: vec![ending("release", release_select(r), now)],
        event: "revoked",
    })
}

/// `revoke-program`: ends every active release of a program that the proven person made (a release of another person is theirs to take back).
///
/// # Errors
/// [`WordFault::NotReleased`] when nobody holds one.
pub(crate) fn revoke_program(
    s: &Snapshot,
    proof: &Proven,
    program: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    let writes: Vec<Write> = s
        .releases
        .iter()
        .filter(|r| r.program == program && r.by == proof.person() && counts(r.ended_at))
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
pub(crate) fn set_mode(s: &Snapshot, proof: &Proven, to: Mode) -> Result<Plan, WordFault> {
    if s.mode == to {
        return Err(WordFault::ModeUnchanged);
    }
    // An emergency stop that any other person could undo protects nothing: only the person who stopped reopens.
    if to == Mode::Open
        && s.stopped_by
            .as_deref()
            .is_some_and(|by| by != proof.person())
    {
        return Err(WordFault::NotYours);
    }
    // A stop that no person's record names (a fail-closed read) may be reopened by anyone with a device; the log says so.
    let event = match (to, &s.stopped_by) {
        (Mode::Open, None) => "reopened-without-stopper",
        (Mode::Open, Some(_)) => "reopened",
        _ => "stopped",
    };
    Ok(Plan {
        writes: vec![Write::SetMode(to, proof.person().to_owned())],
        event,
    })
}

/// `enrol`: a person adds a device key, signed by one of their ACTIVE devices (the first device comes only through recovery, which is not offered
/// yet). A key that was ever enrolled, ended ones included, is never enrolled again.
///
/// # Errors
/// [`WordFault::KeyInvalid`], [`WordFault::KeyKnown`].
pub(crate) fn enrol(
    s: &Snapshot,
    proof: &Proven,
    check: &dyn DeviceCheck,
    key: &str,
) -> Result<Plan, WordFault> {
    if !key_ok(key) || !check.is_key(key) {
        return Err(WordFault::KeyInvalid);
    }
    if s.devices.iter().any(|d| d.public_key == key) {
        return Err(WordFault::KeyKnown);
    }
    let fields = vec![
        ("person", proof.person().to_owned()),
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

/// `remove-device`: ends one active key of the person who signed, never the last one.
///
/// # Errors
/// [`WordFault::KeyUnknown`], [`WordFault::LastDevice`].
pub(crate) fn remove_device(
    s: &Snapshot,
    proof: &Proven,
    key: &str,
    now: i64,
) -> Result<Plan, WordFault> {
    let person = proof.person();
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
