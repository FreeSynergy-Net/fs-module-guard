//! Shared test helpers: real encrypted `TursoStore`s in temp files, a real messenger, real signatures.
#![allow(dead_code, unused_imports)] // each test file uses a different subset
#![allow(clippy::struct_field_names)]

pub mod destination;
pub mod device;
pub mod program;
pub mod rigs;
pub mod world;
pub use world::{Account, Cannot, MessageWorld, Turns};

pub use device::{Device, TestClock};

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};
use ed25519_compact::{KeyPair, Seed};
use fs_guard::{
    AiGrant, Arguments, Caller, Clock, DeviceVerifier, Ed25519Verifier, Gate, Guard, GuardConfig,
    GuardEngine, GuardProof, LocalEnrolment, Method, OwnerOnly, Question, STATE_ID,
    TursoGuardRepository, Verdict, decide_arguments, signed_bytes,
};
use fs_module_message_contract::refusal::DecisionRefusal;
use fs_module_message_contract::{ToolCall, ToolCallDecision, ToolCallRisk};
use fs_objects::traits::UnloggedObjects;
use fs_objects::{Cipher, EncryptionKey, ObjectId, OpenOptions, StaticKeyProvider, TursoStore};
use serde_json::{Value, json};
use tempfile::TempDir;
pub const OWNER: &str = "https://local.invalid/users/owner";
pub const FRIEND: &str = "https://local.invalid/users/friend";
pub const AI: &str = "https://local.invalid/ai/helper";
pub const OTHER_AI: &str = "https://local.invalid/ai/other";

pub fn encrypted() -> OpenOptions {
    let key = EncryptionKey::new(Cipher::Aes256Gcm, vec![7; 32]).expect("a 32-byte key");
    OpenOptions::default()
        .with_key_provider(Arc::new(StaticKeyProvider::new(key)))
        .with_owner(fs_objects::PersonRef {
            id: <fs_types::Reference as fs_types::BasicValue>::parse(OWNER)
                .expect("an owner address"),
            art: fs_types::PersonArt::Person,
            abzug: None,
        })
}

/// One program, on real stores in files that survive a restart.
pub struct World {
    pub dir: TempDir,
    pub store: Arc<TursoStore>,
    pub world: MessageWorld,
    pub engine: Arc<GuardEngine>,
    pub enrolment: LocalEnrolment,
    pub clock: Arc<TestClock>,
    pub owner: Device,
    pub identity: Vec<u8>,
}

async fn turso(path: PathBuf) -> Arc<TursoStore> {
    Arc::new(TursoStore::open_with(path, encrypted()).await.unwrap())
}

pub fn engine_on(
    store: &Arc<TursoStore>,
    clock: &Arc<TestClock>,
    marker: &Path,
) -> (Arc<GuardEngine>, LocalEnrolment) {
    let repo = Arc::new(TursoGuardRepository::open(store.clone()).unwrap());
    GuardEngine::open_with(
        GuardConfig::new(OWNER, marker),
        repo,
        Arc::new(Ed25519Verifier) as Arc<dyn DeviceVerifier>,
        Arc::new(OwnerOnly),
        clock.clone(),
    )
    .unwrap()
}

impl World {
    /// Fresh: no key yet, nothing opened.
    pub async fn fresh() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = turso(dir.path().join("guard.db")).await;
        let world = MessageWorld::default();
        let clock = Arc::new(TestClock::default());
        let (engine, enrolment) = engine_on(&store, &clock, &dir.path().join("guard.stopped"));
        engine.attach(&world).unwrap();
        Self {
            dir,
            store,
            world,
            engine,
            enrolment,
            clock,
            owner: Device::new(OWNER, 1),
            identity: vec![],
        }
    }

    /// The owner's key is in, and the program is open.
    pub async fn open() -> Self {
        let mut w = Self::fresh().await;
        w.enrolment.enrol_owner(&w.owner.public()).await.unwrap();
        w.identity = w.engine.engine_identity().await.unwrap();
        let proof = w.owner.proof(&w.identity, Method::Reopen, &[]);
        w.engine.reopen(&proof).await.unwrap();
        w
    }

    /// Open, with `AI` invited and nothing released.
    pub async fn with_ai() -> Self {
        let w = Self::open().await;
        w.invite(AI).await;
        w
    }

    /// As after a restart: the guard's handles dropped and its file opened again, the messages kept (they are the
    /// message module's). The device stays.
    pub async fn restart(self) -> Self {
        let Self {
            dir,
            store,
            world,
            engine,
            enrolment,
            clock,
            owner,
            identity,
        } = self;
        drop((store, engine, enrolment));
        world.detach_guard();
        let store = turso(dir.path().join("guard.db")).await;
        let (engine, enrolment) = engine_on(&store, &clock, &dir.path().join("guard.stopped"));
        engine.attach(&world).unwrap();
        Self {
            dir,
            store,
            world,
            engine,
            enrolment,
            clock,
            owner,
            identity,
        }
    }

    /// A new account of the message world.
    pub fn account(&self, address: &str) -> Account {
        self.world.add_account(address)
    }

    /// Another conversation, with a message in it.
    pub async fn repo_conversation(&self, id: &str) -> ObjectId {
        let account = self.account(&format!("{id}@example.org"));
        self.deliver(&account, "x@y").await.0
    }

    /// The newest conversation.
    pub fn conversation(&self) -> ObjectId {
        self.world.conversations()[0]
    }

    /// Past the pause between retries.
    pub fn pause(&self) -> &Self {
        self.clock.advance(Duration::seconds(3));
        self
    }

    pub async fn invite(&self, profile: &str) {
        let proof = self
            .owner
            .proof(&self.identity, Method::Invite, &[profile.as_bytes()]);
        self.engine.invite(profile, &proof).await.unwrap();
    }

    pub fn release_proof(&self, profile: &str, risk: &str) -> GuardProof {
        self.owner.proof(
            &self.identity,
            Method::Release,
            &[profile.as_bytes(), risk.as_bytes(), PROGRAM.as_bytes()],
        )
    }

    pub async fn release(&self, profile: &str, risk: ToolCallRisk, name: &str) {
        let grant = AiGrant {
            profile: profile.to_string(),
            risk,
            program: PROGRAM.into(),
        };
        self.engine
            .release(&grant, &self.release_proof(profile, name))
            .await
            .unwrap();
    }

    pub fn stop_proof(&self) -> GuardProof {
        self.owner.proof(&self.identity, Method::Stop, &[])
    }

    pub fn reopen_proof(&self) -> GuardProof {
        self.owner.proof(&self.identity, Method::Reopen, &[])
    }

    /// `check` that has to come back as a question. Moves the clock past the retry pause first.
    pub async fn ask(&self, capability: &str, args: Value) -> Question {
        self.clock.advance(Duration::seconds(3));
        let mut verdict = self.check(capability, args.clone()).await;
        if verdict == Verdict::Refuse(fs_guard::Refusal::NotReleased) {
            // A question needs a release in the tool's own program (ADR 0054); give the least one.
            self.unlock_program_of(capability).await;
            verdict = self.check(capability, args).await;
        }
        match verdict {
            Verdict::Ask(q) => *q,
            other => panic!("expected a question, got {other:?}"),
        }
    }

    pub async fn check(&self, capability: &str, args: Value) -> Verdict {
        let arguments = Arguments::from_value(&args).unwrap();
        self.engine
            .check(&Caller::new(AI), capability, &arguments)
            .await
    }

    /// The record as stored, byte for byte.
    pub async fn record(&self) -> Option<Value> {
        let id: ObjectId = STATE_ID.parse().unwrap();
        self.store
            .read_unlogged(id)
            .await
            .unwrap()
            .map(|o| o.content)
    }

    /// Overwrite the stored record, as someone with the store in hand could.
    pub async fn tamper(&self, change: impl FnOnce(&mut Value)) {
        let id: ObjectId = STATE_ID.parse().unwrap();
        let mut object = self.store.read_unlogged(id).await.unwrap().unwrap();
        change(&mut object.content);
        self.store.put_unlogged(object).await.unwrap();
    }

    /// A message of `sender` arrives, holding nothing.
    pub async fn deliver(&self, account: &Account, sender: &str) -> (ObjectId, ObjectId) {
        self.world.deliver(account, sender, vec![]).await
    }

    /// The call of a question, as the message world shows it.
    pub async fn shown(&self, q: &Question) -> ToolCall {
        self.world
            .call(q.conversation, q.message, &q.call.id)
            .await
            .unwrap()
    }

    pub fn doc_mode(record: &Value) -> &str {
        record["mode"].as_str().unwrap()
    }
}

/// The program a plain `release` of the helpers names.
pub const PROGRAM: &str = "message";

pub fn args(path: &str) -> Value {
    json!({ "path": path })
}

/// What kind of refusal a reason text of the old messenger meant: the door only carries the class.
pub fn class_of(why: &str) -> DecisionRefusal {
    if why.contains("digest") || why.contains("revision") {
        DecisionRefusal::Stale
    } else if why.contains("settled") {
        DecisionRefusal::Settled
    } else if why.contains("not the person asked") {
        DecisionRefusal::NotAskedOf
    } else {
        DecisionRefusal::Invalid
    }
}

/// Refused with this class, and nothing written anywhere: state, shown call, guard log, message writes.
pub async fn refused_as(
    w: &World,
    q: &fs_guard::Question,
    d: ToolCallDecision,
    class: DecisionRefusal,
) {
    let record = w.record().await;
    let shown = w.shown(q).await;
    let log = w.engine.log().await.unwrap().len();
    let writes = w.world.write_calls().len();
    let result = w.world.decide(q.conversation, q.message, d).await;
    assert!(
        matches!(&result, Err(e) if DecisionRefusal::of(e) == Some(class)),
        "expected {class:?}, got {result:?}"
    );
    assert_eq!(w.record().await, record, "the state changed");
    assert_eq!(w.shown(q).await, shown, "what is shown changed");
    assert_eq!(w.engine.log().await.unwrap().len(), log, "logged");
    assert_eq!(w.world.write_calls().len(), writes, "something was written");
}

/// Where the announcements stand now; `next_call` looks only at what comes after.
pub fn listen(w: &World) -> usize {
    w.world.announced().len()
}

/// How the guard last announced the call `id` since `since`.
pub fn next_call(w: &World, since: usize, id: &str) -> ToolCall {
    w.world
        .announced()
        .into_iter()
        .skip(since)
        .rev()
        .find(|(_, _, c)| c.id == id)
        .map(|(_, _, c)| c)
        .expect("the guard announced the call")
}

/// Nothing was announced since `since`.
pub fn silence(w: &World, since: usize) {
    assert_eq!(w.world.announced().len(), since, "expected no announcement");
}
