//! Rows of the glue on the real object host: the person is the door's stamp, a word is one unit, a replay is refused, and a state that moved
//! is refused as a whole.
//!
//! Pattern: Rig over the guard sheet (the kit's host with the module registered) and a stand-in actor map.

#![cfg(unix)]

use std::collections::HashMap;
use std::path::PathBuf;

use fs_core_contract::Acting;
use fs_core_object_host::ObjectHost;
use fs_module_guard_glue::{Actors, Guard, Word};
use fs_module_guard_natives::{DeviceCheck, call_message};
use fs_object_kit::Rig;
use fs_object_kit::door::{call, me, person};

const T0: i64 = 1_794_823_200_000;
const KEY_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const CHALLENGE_1: &[u8] = b"challenge-0123456789";
const CHALLENGE_2: &[u8] = b"challenge-9876543210";

/// A signature is good when it is the message itself.
struct Fake;

impl DeviceCheck for Fake {
    fn verify(&self, _: &str, message: &[u8], signature: &[u8]) -> bool {
        signature == message
    }

    fn is_key(&self, _: &str) -> bool {
        true
    }
}

struct Map(HashMap<String, String>);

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

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bases() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fs-module-guard-rows/tests/base_actors")
}

/// A rig with person 8 holding an actor record and one enrolled device (key A), and the map of their actor.
async fn ready() -> (Rig, Map, String) {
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

fn word<'a>(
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

async fn run(
    rig: &Rig,
    map: &Map,
    human: &fs_core_door_client::Verified,
    seat: &fs_core_door_client::Verified,
    w: &Word<'_>,
) -> Result<&'static str, String> {
    let guard = Guard {
        host: &rig.host,
        key: &rig.key,
        check: &Fake,
        actors: map,
    };
    guard
        .run(human, seat, &seat.write().unwrap(), w, T0 + 10)
        .await
        .map_err(|f| f.code().to_owned())
}

async fn count(
    host: &ObjectHost,
    rig: &Rig,
    kind: &str,
    seat: &fs_core_door_client::Verified,
) -> usize {
    host.module_list_owned(kind, &rig.key, seat, None, 100)
        .await
        .unwrap()
        .records
        .len()
}

#[tokio::test]
async fn an_invite_writes_the_invitation_the_challenge_and_the_log_in_one_unit_and_a_replay_is_refused()
 {
    let (rig, map, _who) = ready().await;
    let (human, seat) = (me(8), call(3, Acting::Machine, None, true));
    let args = [("participant", "seat-1")];
    let signature = call_message("guard.invite", &args, CHALLENGE_1);
    let w = word("guard.invite", &args, CHALLENGE_1, &signature);
    assert_eq!(run(&rig, &map, &human, &seat, &w).await, Ok("invited"));
    for (kind, n) in [("Invitation", 1), ("Challenge", 1), ("GuardLog", 1)] {
        assert_eq!(count(&rig.host, &rig, kind, &seat).await, n, "{kind}");
    }
    // The same signed call again: its challenge is used.
    assert_eq!(
        run(&rig, &map, &human, &seat, &w).await,
        Err("guard-challenge-used".to_owned())
    );
    assert_eq!(count(&rig.host, &rig, "Invitation", &seat).await, 1);
}

#[tokio::test]
async fn a_call_that_is_no_persons_hand_a_seat_of_another_person_and_a_bad_signature_write_nothing()
{
    let (rig, map, _who) = ready().await;
    let seat = call(3, Acting::Machine, None, true);
    let args = [("participant", "seat-1")];
    let good = call_message("guard.invite", &args, CHALLENGE_2);
    let w = word("guard.invite", &args, CHALLENGE_2, &good);
    // An AI seat is no person's own hand.
    let ai = call(4, Acting::Ai, None, true);
    assert_eq!(
        run(&rig, &map, &ai, &seat, &w).await,
        Err("guard-not-person".to_owned())
    );
    // The seat acts for person 8; the call of person 7 names another person.
    let other = me(7);
    assert_eq!(
        run(&rig, &map, &other, &seat, &w).await,
        Err("guard-seat-mismatch".to_owned())
    );
    // A signature over another word proves nothing.
    let forged = call_message("guard.uninvite", &args, CHALLENGE_2);
    let bad = word("guard.invite", &args, CHALLENGE_2, &forged);
    assert_eq!(
        run(&rig, &map, &me(8), &seat, &bad).await,
        Err("guard-proof-missing".to_owned())
    );
    for kind in ["Invitation", "Challenge", "GuardLog"] {
        assert_eq!(count(&rig.host, &rig, kind, &seat).await, 0, "{kind}");
    }
}
