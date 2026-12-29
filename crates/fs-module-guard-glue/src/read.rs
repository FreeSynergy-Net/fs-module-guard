//! The snapshot of the guard: every record of its kinds that the person owns, read through the module seat, ended ones included.
//!
//! Pattern: Read model - the host rows are kept next to the plan's view of them, so a write can name the exact record and its revision.

use fs_core_door_client::Verified;
use fs_core_object_host::{ModuleKey, ObjectHost, RecordRow};
use fs_module_guard_natives::{
    Device, GuardCall, Invitation, IssuedChallenge, Mode, Release, Snapshot, read_mode,
};

use crate::{Actors, GlueFault};

/// The kinds the guard reads, by their host names.
pub(crate) const KINDS: [&str; 6] = [
    "Invitation",
    "Release",
    "DeviceKey",
    "GuardCall",
    "GuardMode",
    "Challenge",
];

/// What was read: the plan's view and the records behind it.
pub(crate) struct Loaded {
    pub(crate) snapshot: Snapshot,
    pub(crate) records: Vec<(&'static str, RecordRow)>,
}

pub(crate) fn field<'a>(row: &'a RecordRow, name: &str) -> Option<&'a str> {
    row.values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

/// `endedAt` as milliseconds; a value that cannot be read counts as ended (fail closed).
fn ended(row: &RecordRow) -> Option<i64> {
    field(row, "ended-at").map(|v| v.parse().unwrap_or(0))
}

fn text(row: &RecordRow, name: &str) -> String {
    field(row, name).unwrap_or_default().to_owned()
}

/// A reference field of an actor kind as the person's text; an actor the map does not know refuses the whole read (no guess from the raw id).
fn person(row: &RecordRow, name: &str, actors: &dyn Actors) -> Result<String, GlueFault> {
    actors
        .person_of(&text(row, name))
        .ok_or(GlueFault::ActorUnknown)
}

async fn all(
    host: &ObjectHost,
    key: &ModuleKey,
    seat: &Verified,
    kind: &str,
) -> Result<Vec<RecordRow>, GlueFault> {
    let mut rows = Vec::new();
    let mut after = None;
    loop {
        let page = host
            .module_list_owned(kind, key, seat, after.as_ref(), 64)
            .await?;
        rows.extend(page.records);
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(rows),
        }
    }
}

/// Reads the whole state of the guard of the person of `seat`.
///
/// # Errors
/// The refusals of the host.
pub(crate) async fn load(
    host: &ObjectHost,
    key: &ModuleKey,
    seat: &Verified,
    actors: &dyn Actors,
) -> Result<Loaded, GlueFault> {
    let mut snapshot = Snapshot {
        mode: Mode::Stopped,
        invitations: vec![],
        releases: vec![],
        devices: vec![],
        stopped_by: None,
        calls: vec![],
        challenges: vec![],
    };
    let mut records = Vec::new();
    let mut mode_word = None;
    for kind in KINDS {
        for row in all(host, key, seat, kind).await? {
            match kind {
                "Invitation" => snapshot.invitations.push(Invitation {
                    participant: text(&row, "participant"),
                    by: person(&row, "by", actors)?,
                    ended_at: ended(&row),
                }),
                "Release" => snapshot.releases.push(Release {
                    participant: text(&row, "participant"),
                    program: text(&row, "program"),
                    risk: text(&row, "risk"),
                    by: person(&row, "by", actors)?,
                    ended_at: ended(&row),
                }),
                "DeviceKey" => snapshot.devices.push(Device {
                    person: person(&row, "person", actors)?,
                    public_key: text(&row, "public-key"),
                    ended_at: ended(&row),
                }),
                "GuardCall" => snapshot.calls.push(GuardCall {
                    call_id: text(&row, "call-id"),
                    caller: text(&row, "caller"),
                    stage: text(&row, "stage"),
                    risk: text(&row, "risk"),
                    digest: text(&row, "digest"),
                }),
                "GuardMode" => {
                    mode_word = field(&row, "mode").map(str::to_owned);
                    snapshot.stopped_by = field(&row, "stopped-by").map(str::to_owned);
                }
                _ => snapshot.challenges.push(IssuedChallenge {
                    value: crate::write::unhex(&text(&row, "value")),
                    // An expiry that cannot be read counts as expired (fail closed).
                    expires_at: field(&row, "expires-at")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0),
                    used: field(&row, "used-at").is_some(),
                }),
            }
            records.push((kind, row));
        }
    }
    snapshot.mode = read_mode(mode_word.as_deref());
    Ok(Loaded { snapshot, records })
}
