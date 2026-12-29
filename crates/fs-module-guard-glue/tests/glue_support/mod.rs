#![allow(dead_code)]

//! The shared helpers of the glue rows: the host rig over the guard sheet, a stand-in device check and actor map, a counting source of bytes and
//! one runner per call.
//!
//! Pattern: Table of rows.

#![cfg(unix)]

use std::collections::HashMap;
use std::path::PathBuf;

use fs_core_contract::Acting;
use fs_module_guard_glue::{Actors, Entropy, Guard, Word};
use fs_module_guard_natives::DeviceCheck;
use fs_object_kit::Rig;
use fs_object_kit::door::{call, me, person};

pub const T0: i64 = 1_794_823_200_000;
pub const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const GUARD: &str = "guard-host-1";

/// A counting source of bytes: every draw differs (a row needs to know the challenge, and the challenge value is unique).
pub struct Fixed(pub std::sync::atomic::AtomicU8);

impl Entropy for Fixed {
    fn bytes(&self, n: usize) -> Option<Vec<u8>> {
        Some(vec![
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            n
        ])
    }
}

/// A source that always fails.
pub struct Broken;

impl Entropy for Broken {
    fn bytes(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

pub static COUNTER: Fixed = Fixed(std::sync::atomic::AtomicU8::new(1));

/// A signature is good when it is the message itself.
pub struct Fake;

impl DeviceCheck for Fake {
    fn verify(&self, _: &str, message: &[u8], signature: &[u8]) -> bool {
        signature == message
    }

    fn is_key(&self, _: &str) -> bool {
        true
    }
}

pub struct Map(pub HashMap<String, String>);

impl Actors for Map {
    fn actor_of(&self, person: &str) -> Option<String> {
        self.0.get(person).cloned()
    }

    fn person_of(&self, actor: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(_, a)| *a == actor)
            .map(|(p, _)| p.clone())
    }
}

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn bases() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fs-module-guard-rows/tests/base_actors")
}

/// A rig with person 8 holding an actor record and one enrolled device (key A), and the map of their actor.
pub async fn ready() -> (Rig, Map, String) {
    let rig = Rig::open_with(&folder(), &[bases().as_path()], 1_000_000, T0)
        .await
        .expect("the guard sheet registers");
    let who = person(8).canonical();
    let human = me(8);
    let actor = rig
        .host
        .create(
            "Actor",
            &[("title".to_owned(), "person 8".to_owned())],
            &human.write().unwrap(),
            T0,
        )
        .await
        .unwrap()
        .id
        .to_string();
    let map = Map(HashMap::from([(who.clone(), actor.clone())]));
    let seat = call(3, Acting::Machine, None, true);
    rig.host
        .module_create(
            "DeviceKey",
            &rig.key,
            &[
                ("person".to_owned(), actor),
                ("key-type".to_owned(), "ed25519".to_owned()),
                ("public-key".to_owned(), KEY_A.to_owned()),
            ],
            &seat.write().unwrap(),
            T0 + 1,
        )
        .await
        .unwrap();
    (rig, map, who)
}

pub fn word<'a>(
    name: &'a str,
    args: &'a [(&'a str, &'a str)],
    challenge: &'a [u8],
    signature: &'a [u8],
) -> Word<'a> {
    Word {
        name,
        args,
        challenge,
        public_key: KEY_A,
        signature,
    }
}

pub fn guard<'a>(rig: &'a Rig, map: &'a Map, id: &'a str) -> Guard<'a> {
    Guard {
        host: &rig.host,
        key: &rig.key,
        check: &Fake,
        actors: map,
        guard_id: id,
        entropy: &COUNTER,
    }
}

pub async fn run(
    rig: &Rig,
    map: &Map,
    human: &fs_core_door_client::Verified,
    seat: &fs_core_door_client::Verified,
    w: &Word<'_>,
    now: i64,
) -> Result<&'static str, String> {
    guard(rig, map, GUARD)
        .run(human, seat, &seat.write().unwrap(), w, now)
        .await
        .map_err(|f| f.code().to_owned())
}

pub async fn issue(
    rig: &Rig,
    map: &Map,
    human: &fs_core_door_client::Verified,
    seat: &fs_core_door_client::Verified,
    now: i64,
) -> Vec<u8> {
    guard(rig, map, GUARD)
        .issue_challenge(human, seat, &seat.write().unwrap(), now)
        .await
        .expect("the guard issues a challenge")
}

pub async fn count(rig: &Rig, kind: &str, seat: &fs_core_door_client::Verified) -> usize {
    rig.host
        .module_list_owned(kind, &rig.key, seat, None, 100)
        .await
        .unwrap()
        .records
        .len()
}
