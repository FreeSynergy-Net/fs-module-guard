//! A plan as the writes of ONE host unit: the plan's writes, the challenge row, and the log row.
//!
//! Pattern: Translator - the pure plan names records by their field values; here they become host records with their ids and revisions.

use fs_core_object_host::{ModuleWrite, RecordRow};
use fs_module_guard_natives::{Mode, Plan, Write};

use crate::read::field;
use crate::{Actors, GlueFault};

/// Lower-case hex of bytes (the challenge row holds its value as text).
pub(crate) fn hex_of(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The bytes of a hex text; a value that is not hex gives nothing (so it matches no challenge).
pub(crate) fn unhex(text: &str) -> Vec<u8> {
    let digits: Option<Vec<u8>> = text
        .bytes()
        .map(|c| (c as char).to_digit(16).and_then(|d| u8::try_from(d).ok()))
        .collect();
    match digits {
        Some(d) if d.len() % 2 == 0 => d.chunks(2).map(|p| p[0] * 16 + p[1]).collect(),
        _ => Vec::new(),
    }
}

/// The host name of a kind key of the plans.
fn kind_name(kind: &str) -> &'static str {
    match kind {
        "invitation" => "Invitation",
        "release" => "Release",
        "device-key" => "DeviceKey",
        _ => "GuardCall",
    }
}

fn pair((name, value): &(&str, String)) -> (String, String) {
    ((*name).to_owned(), value.clone())
}

/// The active record of `kind` whose fields hold the `select` values (references compared through the actor map).
fn locate<'a>(
    records: &'a [(&'static str, RecordRow)],
    kind: &str,
    select: &[(&str, String)],
    actors: &dyn Actors,
) -> Option<&'a RecordRow> {
    records
        .iter()
        .filter(|(k, row)| *k == kind && field(row, "ended-at").is_none())
        .map(|(_, row)| row)
        .find(|row| {
            select.iter().all(|(name, want)| {
                let have = field(row, name).unwrap_or_default();
                have == want || actors.person_of(have).as_deref() == Some(want.as_str())
            })
        })
}

/// The challenge is consumed by an update under the revision read: a second call over it finds the revision moved.
fn use_challenge(
    challenge: &[u8],
    records: &[(&'static str, RecordRow)],
    now: i64,
) -> Result<ModuleWrite, GlueFault> {
    let hex = hex_of(challenge);
    let row = records
        .iter()
        .filter(|(k, _)| *k == "Challenge")
        .map(|(_, row)| row)
        .find(|row| field(row, "value") == Some(hex.as_str()))
        .ok_or(GlueFault::Changed)?;
    Ok(ModuleWrite::Update {
        kind: "Challenge".to_owned(),
        id: row.id,
        expect: row.revision,
        fields: vec![("used-at".to_owned(), now.to_string())],
    })
}

/// The mode record: an update of the one that exists, or its first creation.
fn set_mode(mode: Mode, by: &str, records: &[(&'static str, RecordRow)]) -> ModuleWrite {
    let word = if mode == Mode::Open {
        "open"
    } else {
        "stopped"
    };
    let stopped_by = if mode == Mode::Open {
        String::new()
    } else {
        by.to_owned()
    };
    let fields = vec![
        ("mode".to_owned(), word.to_owned()),
        ("stopped-by".to_owned(), stopped_by),
    ];
    if let Some((_, row)) = records.iter().find(|(k, _)| *k == "GuardMode") {
        return ModuleWrite::Update {
            kind: "GuardMode".to_owned(),
            id: row.id,
            expect: row.revision,
            fields,
        };
    }
    let mut all = fields;
    all.push(("marker".to_owned(), "guard".to_owned()));
    ModuleWrite::Create {
        kind: "GuardMode".to_owned(),
        fields: all,
    }
}

/// The units of host writes of `plan`, plus the log row of the word.
///
/// # Errors
/// [`GlueFault::ActorUnknown`] when a person has no actor record; [`GlueFault::Changed`] when a record the plan names is not there any more.
pub(crate) fn to_writes(
    plan: &Plan,
    records: &[(&'static str, RecordRow)],
    actors: &dyn Actors,
    person: &str,
    now: i64,
) -> Result<Vec<ModuleWrite>, GlueFault> {
    let actor = |who: &str| actors.actor_of(who).ok_or(GlueFault::ActorUnknown);
    let mut out = Vec::new();
    for write in &plan.writes {
        match write {
            Write::IssueChallenge { value, expires_at } => out.push(ModuleWrite::Create {
                kind: "Challenge".to_owned(),
                fields: vec![
                    ("value".to_owned(), hex_of(value)),
                    ("expires-at".to_owned(), expires_at.to_string()),
                ],
            }),
            Write::UseChallenge(challenge) => out.push(use_challenge(challenge, records, now)?),
            Write::Create { kind, fields } => {
                let mut mapped = Vec::new();
                for field in fields {
                    let (name, value) = pair(field);
                    let value = if name == "by" || name == "person" {
                        actor(&value)?
                    } else {
                        value
                    };
                    mapped.push((name, value));
                }
                out.push(ModuleWrite::Create {
                    kind: kind_name(kind).to_owned(),
                    fields: mapped,
                });
            }
            Write::End { kind, select, at } => {
                let row =
                    locate(records, kind_name(kind), select, actors).ok_or(GlueFault::Changed)?;
                let mut fields = vec![("ended-at".to_owned(), at.to_string())];
                if *kind == "invitation" {
                    // The seat is free to be invited again: the unique key of the active invitation takes a tag no seat can equal.
                    fields.push(("active-seat".to_owned(), format!("ended:{}", row.id)));
                }
                out.push(ModuleWrite::Update {
                    kind: kind_name(kind).to_owned(),
                    id: row.id,
                    expect: row.revision,
                    fields,
                });
            }
            Write::SetStage { call_id, stage } => {
                let want = [("call-id", call_id.clone())];
                let row = locate(records, "GuardCall", &want, actors).ok_or(GlueFault::Changed)?;
                out.push(ModuleWrite::Update {
                    kind: "GuardCall".to_owned(),
                    id: row.id,
                    expect: row.revision,
                    fields: vec![("stage".to_owned(), (*stage).to_owned())],
                });
            }
            Write::SetMode(mode, by) => out.push(set_mode(*mode, by, records)),
        }
    }
    out.push(ModuleWrite::Create {
        kind: "GuardLog".to_owned(),
        fields: vec![
            ("event".to_owned(), plan.event.to_owned()),
            ("actor".to_owned(), person.to_owned()),
            ("at".to_owned(), now.to_string()),
        ],
    });
    Ok(out)
}

/// The records the decision stood on, as guards of the unit (G3): the device that signed, and the invitation of the seat a word depends on. If
/// one of them was ended, trashed or changed since the read, the whole unit is refused and nothing is written.
///
/// # Errors
/// [`GlueFault::Changed`] when a record the word stands on is not in the snapshot (it moved before the read ended).
pub(crate) fn guards(
    records: &[(&'static str, RecordRow)],
    actors: &dyn Actors,
    person: &str,
    word: &crate::Word<'_>,
) -> Result<Vec<ModuleWrite>, GlueFault> {
    let mut out = Vec::new();
    let mut guard = |kind: &'static str, select: &[(&str, String)]| -> Result<(), GlueFault> {
        let row = locate(records, kind, select, actors).ok_or(GlueFault::Changed)?;
        out.push(ModuleWrite::Guard {
            kind: kind.to_owned(),
            id: row.id,
            expect: row.revision,
        });
        Ok(())
    };
    guard(
        "DeviceKey",
        &[
            ("person", person.to_owned()),
            ("public-key", word.public_key.to_owned()),
        ],
    )?;
    if word.name == "guard.release"
        && let Some((_, seat)) = word.args.iter().find(|(n, _)| *n == "participant")
    {
        guard("Invitation", &[("participant", (*seat).to_owned())])?;
    }
    Ok(out)
}
