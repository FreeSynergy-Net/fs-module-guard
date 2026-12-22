//! The message world of the guard's tests: an in-memory stand-in for the message module.
//!
//! Pattern: Fake (Test Double). It implements ONLY the traits of `fs-module-message-contract` 0.2: `MessageReads`,
//! `GuardAttach` and, behind the port it hands back, `GuardWrites`. It has no legacy messenger, no ingest
//! pipeline, no accounts or providers of the real module: a test builds what it needs through the contract's
//! words (conversations, messages, tool calls, sender kinds). The module's own duties that the guard meets
//! (calling `decide`, `stop_conversation`, `open_for_reports`, `sender_kind`) are played by the `deliver`,
//! `decide`, `stop` and `report` methods here, and nothing else.
#![allow(dead_code, clippy::result_large_err)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use fs_kernel_interfaces::module::Refusal;
use fs_module_message_contract::refusal::{
    ENGINE_CLAIMED, GUARD_ATTACHED, PROVIDERS_REGISTERED, STORE_SHARED, already_held, not_found,
};
use fs_module_message_contract::{
    EngineGuard, EntryCursor, EntryPage, GuardAttach, GuardProfile, GuardWrites, Lease,
    MessageEntry, MessageReads, PlacedCall, ReportGate, SenderKind, SenderLookup, SenderName,
    SettledCalls, StoreIdentity, ToolCall, ToolCallOutcome, ToolCallState, TurnStop,
    TurnStopOutcome,
};
use fs_objects::ObjectId;

/// How many messages one page of the world holds.
const PAGE: usize = 3;

/// An account of the world: only what a conversation needs to say where it came from.
#[derive(Clone, Debug)]
pub struct Account {
    /// Its id.
    pub id: ObjectId,
    /// Its address.
    pub address: String,
}

/// What a provider answers when asked to end its turns.
#[derive(Debug)]
pub enum Cannot {
    /// It cannot end a turn.
    Unsupported(String),
    /// It tried and failed.
    Failed(String),
}

/// A provider as the world knows it: all it can do is end its turns.
#[async_trait]
pub trait Turns: Send + Sync {
    /// End the turns. The default says it cannot.
    async fn end(&self) -> Result<(), Cannot> {
        Err(Cannot::Unsupported("cannot end a turn".into()))
    }
}

struct Message {
    id: ObjectId,
    sender: String,
    kind: SenderKind,
    calls: Vec<ToolCall>,
}

struct Conversation {
    id: ObjectId,
    account: Option<ObjectId>,
    profile: Option<String>,
    /// Oldest first.
    messages: Vec<Message>,
}

#[derive(Default)]
struct State {
    accounts: Vec<Account>,
    conversations: Vec<Conversation>,
    providers: Vec<(ObjectId, Arc<dyn Turns>)>,
    guard: Option<Arc<dyn EngineGuard>>,
    senders: Option<Arc<dyn SenderLookup>>,
    announced: Vec<(ObjectId, ObjectId, ToolCall)>,
    calls: Vec<&'static str>,
}

struct Shared {
    state: Mutex<State>,
    claimed: AtomicBool,
}

/// The world. Cheap to clone; every clone is the same world.
#[derive(Clone)]
pub struct MessageWorld(Arc<Shared>);

impl Default for MessageWorld {
    fn default() -> Self {
        Self(Arc::new(Shared {
            state: Mutex::new(State::default()),
            claimed: AtomicBool::new(false),
        }))
    }
}

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MessageWorld {
    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.0)
    }

    /// The store the world itself sits on (the guard must never sit on it).
    pub fn own_store() -> StoreIdentity {
        StoreIdentity::new(7)
    }

    /// Test-only: the guard goes (as when its program is closed), so a new one can attach.
    pub fn detach_guard(&self) {
        let mut s = self.state();
        s.guard = None;
        s.senders = None;
    }

    /// A new account.
    pub fn add_account(&self, address: &str) -> Account {
        let account = Account {
            id: ObjectId::new(),
            address: address.into(),
        };
        self.state().accounts.push(account.clone());
        account
    }

    /// A provider for an account.
    pub fn register_provider(&self, account: ObjectId, provider: Arc<dyn Turns>) {
        self.state().providers.push((account, provider));
    }

    /// The conversations, newest first.
    pub fn conversations(&self) -> Vec<ObjectId> {
        self.state()
            .conversations
            .iter()
            .rev()
            .map(|c| c.id)
            .collect()
    }

    /// Test-only: the writes the guard made, in order (`place_question`, `update_call`, ...; announcing writes nothing).
    pub fn write_calls(&self) -> Vec<&'static str> {
        self.state()
            .calls
            .iter()
            .copied()
            .filter(|c| *c != "announce_call")
            .collect()
    }

    /// Test-only: what the guard announced without writing.
    pub fn announced(&self) -> Vec<(ObjectId, ObjectId, ToolCall)> {
        self.state().announced.clone()
    }
}

/// A call the module keeps as cancelled: nothing to choose any more.
pub(super) fn cancelled(call: &mut ToolCall) {
    call.state = ToolCallState::Settled;
    call.outcome = ToolCallOutcome::Cancelled;
    call.options.clear();
}

/// A report kept as cancelled: it also carries no asker.
pub(super) fn cancelled_report(call: &mut ToolCall) {
    cancelled(call);
    call.asked_of.clear();
}

pub(super) fn unsupported() -> Refusal {
    Refusal::saying(
        &fs_kernel_interfaces::module::kinds::UNSUPPORTED,
        "no guard attached",
    )
}

mod module_side;
mod port;
mod reads;

pub use port::WorldPort;
