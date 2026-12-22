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

    /// A message arrives from `sender`, holding `calls`. As the message module would: the sender's kind is
    /// asked of the attached guard's lookup, and the calls of an AI are asked of its report gate (shut: they land
    /// as cancelled). Returns where it landed.
    pub async fn deliver(
        &self,
        account: &Account,
        sender: &str,
        calls: Vec<ToolCall>,
    ) -> (ObjectId, ObjectId) {
        let (guard, senders) = {
            let s = self.state();
            (s.guard.clone(), s.senders.clone())
        };
        let name = SenderName::parse(sender);
        let kind = match (&senders, &name) {
            (Some(lookup), Some(name)) => lookup.sender_kind(name).await,
            _ => SenderKind::Unknown,
        };
        let mut calls = calls;
        if kind != SenderKind::Person && !calls.is_empty() {
            let gate = match (&guard, &name) {
                (Some(g), Some(n)) => g.open_for_reports(n).await,
                _ => ReportGate::Shut,
            };
            if gate == ReportGate::Shut {
                calls.iter_mut().for_each(cancelled_report);
            }
        }
        let mut s = self.state();
        let id = ObjectId::new();
        let message = Message {
            id,
            sender: sender.into(),
            kind,
            calls,
        };
        let at = s
            .conversations
            .iter()
            .position(|c| c.account == Some(account.id));
        let at = at.unwrap_or_else(|| {
            s.conversations.push(Conversation {
                id: ObjectId::new(),
                account: Some(account.id),
                profile: None,
                messages: Vec::new(),
            });
            s.conversations.len() - 1
        });
        s.conversations[at].messages.push(message);
        (s.conversations[at].id, id)
    }

    /// A tool call is reported into a message already there, as a late report of its sender would be.
    pub async fn report(&self, message: ObjectId, mut call: ToolCall) -> Result<(), Refusal> {
        let (guard, sender) = {
            let s = self.state();
            let sender = s
                .conversations
                .iter()
                .flat_map(|c| &c.messages)
                .find(|m| m.id == message)
                .map(|m| m.sender.clone())
                .ok_or_else(|| not_found(&message.to_string()))?;
            (s.guard.clone(), sender)
        };
        let gate = match (guard, SenderName::parse(&sender)) {
            (Some(g), Some(n)) => g.open_for_reports(&n).await,
            _ => ReportGate::Shut,
        };
        if gate == ReportGate::Shut {
            cancelled_report(&mut call);
        }
        let mut s = self.state();
        let held = s
            .conversations
            .iter_mut()
            .flat_map(|c| &mut c.messages)
            .find(|m| m.id == message)
            .ok_or_else(|| not_found(&message.to_string()))?;
        held.calls.retain(|c| c.id != call.id);
        held.calls.push(call);
        Ok(())
    }

    /// A person's answer to a question: handed to the attached guard, as the module does for `Decide`.
    pub async fn decide(
        &self,
        conversation: ObjectId,
        message: ObjectId,
        decision: fs_module_message_contract::ToolCallDecision,
    ) -> Result<(), Refusal> {
        let guard = self.state().guard.clone().ok_or_else(unsupported)?;
        guard.decide(conversation, message, decision).await
    }

    /// The stop of one conversation, handed to the attached guard.
    pub async fn stop(&self, conversation: ObjectId) -> Result<(), Refusal> {
        let (guard, known) = {
            let s = self.state();
            (
                s.guard.clone(),
                s.conversations.iter().any(|c| c.id == conversation),
            )
        };
        if !known {
            return Err(not_found(&conversation.to_string()));
        }
        guard
            .ok_or_else(unsupported)?
            .stop_conversation(conversation)
            .await
    }

    /// One message as the guard reads it, through the contract's reads (pages walked to the end).
    pub async fn message(
        &self,
        conversation: ObjectId,
        message: ObjectId,
    ) -> Result<MessageEntry, Refusal> {
        let mut after: Option<EntryCursor> = None;
        loop {
            let page = self.entries(conversation, after.as_ref()).await?;
            if let Some(found) = page.items.into_iter().find(|m| m.message == message) {
                return Ok(found);
            }
            match page.next {
                Some(next) => after = Some(next),
                None => return Err(not_found(&message.to_string())),
            }
        }
    }

    /// The call `id` of a message, as the guard reads it.
    pub async fn call(
        &self,
        conversation: ObjectId,
        message: ObjectId,
        id: &str,
    ) -> Option<ToolCall> {
        self.message(conversation, message)
            .await
            .ok()?
            .calls
            .into_iter()
            .find(|c| c.id == id)
    }

    /// Test-only: what an undo of the message module's store would do: show `call` again as it was.
    pub fn put_back(&self, message: ObjectId, call: ToolCall) {
        let mut s = self.state();
        let held = s
            .conversations
            .iter_mut()
            .flat_map(|c| &mut c.messages)
            .find(|m| m.id == message)
            .expect("the message is there");
        held.calls.retain(|c| c.id != call.id);
        held.calls.push(call);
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
fn cancelled(call: &mut ToolCall) {
    call.state = ToolCallState::Settled;
    call.outcome = ToolCallOutcome::Cancelled;
    call.options.clear();
}

/// A report kept as cancelled: it also carries no asker.
fn cancelled_report(call: &mut ToolCall) {
    cancelled(call);
    call.asked_of.clear();
}

fn unsupported() -> Refusal {
    Refusal::saying(
        &fs_kernel_interfaces::module::kinds::UNSUPPORTED,
        "no guard attached",
    )
}

#[async_trait]
impl MessageReads for MessageWorld {
    async fn entries(
        &self,
        conversation: ObjectId,
        after: Option<&EntryCursor>,
    ) -> Result<EntryPage, Refusal> {
        let s = self.state();
        let conv = s
            .conversations
            .iter()
            .find(|c| c.id == conversation)
            .ok_or_else(|| not_found(&conversation.to_string()))?;
        let all: Vec<MessageEntry> = conv
            .messages
            .iter()
            .rev()
            .map(|m| MessageEntry {
                message: m.id,
                sender_kind: m.kind,
                calls: m.calls.clone(),
            })
            .collect();
        let start = after
            .and_then(|c| c.as_str().parse::<usize>().ok())
            .unwrap_or(0)
            .min(all.len());
        let end = (start + PAGE).min(all.len());
        let next = (end < all.len()).then(|| EntryCursor::from_opaque(end.to_string()));
        Ok(EntryPage {
            items: all[start..end].to_vec(),
            next,
        })
    }

    fn claim(&self) -> Result<Lease, Refusal> {
        if self.0.claimed.swap(true, Ordering::SeqCst) {
            return Err(already_held(ENGINE_CLAIMED));
        }
        let shared = self.0.clone();
        Ok(Lease::new(move || {
            shared.claimed.store(false, Ordering::SeqCst);
        }))
    }
}

impl GuardAttach for MessageWorld {
    type Port = WorldPort;

    fn attach(
        &self,
        guard: Arc<dyn EngineGuard>,
        senders: Arc<dyn SenderLookup>,
        store: Option<StoreIdentity>,
    ) -> Result<WorldPort, Refusal> {
        if store == Some(Self::own_store()) {
            return Err(already_held(STORE_SHARED));
        }
        let mut s = self.state();
        if !s.providers.is_empty() {
            return Err(already_held(PROVIDERS_REGISTERED));
        }
        if s.guard.is_some() {
            return Err(already_held(GUARD_ATTACHED));
        }
        s.guard = Some(guard);
        s.senders = Some(senders);
        Ok(WorldPort(self.0.clone()))
    }
}

/// What the world hands the guard for its writes.
pub struct WorldPort(Arc<Shared>);

#[async_trait]
impl GuardWrites for WorldPort {
    async fn place_question(
        &self,
        conversation: Option<ObjectId>,
        profile: &GuardProfile,
        call: ToolCall,
    ) -> Result<PlacedCall, Refusal> {
        let mut s = lock(&self.0);
        s.calls.push("place_question");
        let at = if let Some(id) = conversation {
            s.conversations
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| not_found(&id.to_string()))?
        } else {
            let at = s
                .conversations
                .iter()
                .position(|c| c.profile.as_deref() == Some(profile.as_str()));
            at.unwrap_or_else(|| {
                s.conversations.push(Conversation {
                    id: ObjectId::new(),
                    account: None,
                    profile: Some(profile.as_str().to_owned()),
                    messages: Vec::new(),
                });
                s.conversations.len() - 1
            })
        };
        let id = ObjectId::new();
        s.conversations[at].messages.push(Message {
            id,
            sender: "guard".into(),
            kind: SenderKind::Software,
            calls: vec![call],
        });
        Ok(PlacedCall {
            conversation: s.conversations[at].id,
            message: id,
        })
    }

    async fn update_call(&self, message: ObjectId, call: ToolCall) -> Result<(), Refusal> {
        let mut s = lock(&self.0);
        s.calls.push("update_call");
        let held = s
            .conversations
            .iter_mut()
            .flat_map(|c| &mut c.messages)
            .find(|m| m.id == message)
            .ok_or_else(|| not_found(&message.to_string()))?;
        match held.calls.iter_mut().find(|c| c.id == call.id) {
            Some(one) if one.state == ToolCallState::Settled => {}
            Some(one) => {
                let detail = if call.detail.is_empty() {
                    one.detail.clone()
                } else {
                    call.detail.clone()
                };
                *one = ToolCall { detail, ..call };
            }
            None => held.calls.push(call),
        }
        Ok(())
    }

    async fn announce_call(
        &self,
        conversation: ObjectId,
        message: ObjectId,
        call: ToolCall,
    ) -> Result<(), Refusal> {
        let mut s = lock(&self.0);
        s.calls.push("announce_call");
        let mut call = call;
        if call.detail.is_empty() {
            // An empty detail takes the one shown.
            let shown = s
                .conversations
                .iter()
                .flat_map(|c| &c.messages)
                .find(|m| m.id == message)
                .and_then(|m| m.calls.iter().find(|c| c.id == call.id))
                .map(|c| c.detail.clone());
            call.detail = shown.unwrap_or_default();
        }
        s.announced.push((conversation, message, call));
        Ok(())
    }

    async fn delete_settled_question(&self, message: ObjectId) -> Result<(), Refusal> {
        let mut s = lock(&self.0);
        s.calls.push("delete_settled_question");
        for conv in &mut s.conversations {
            conv.messages.retain(|m| {
                !(m.id == message
                    && !m.calls.is_empty()
                    && m.calls
                        .iter()
                        .all(|c| c.state == ToolCallState::Settled && !c.asked_of.is_empty()))
            });
        }
        Ok(())
    }

    async fn settle_open_calls(
        &self,
        conversation: Option<ObjectId>,
    ) -> Result<SettledCalls, Refusal> {
        let mut s = lock(&self.0);
        s.calls.push("settle_open_calls");
        let mut settled = 0;
        for conv in &mut s.conversations {
            if conversation.is_some_and(|c| c != conv.id) {
                continue;
            }
            for call in conv.messages.iter_mut().flat_map(|m| &mut m.calls) {
                if call.state != ToolCallState::Settled {
                    cancelled(call);
                    settled += 1;
                }
            }
        }
        Ok(SettledCalls {
            settled,
            unreadable: 0,
        })
    }

    async fn stop_turns(
        &self,
        conversation: Option<ObjectId>,
        wait: Duration,
    ) -> Result<Vec<TurnStop>, Refusal> {
        let asked: Vec<(ObjectId, Arc<dyn Turns>)> = {
            let mut s = lock(&self.0);
            s.calls.push("stop_turns");
            let only = match conversation {
                Some(id) => Some(
                    s.conversations
                        .iter()
                        .find(|c| c.id == id)
                        .ok_or_else(|| not_found(&id.to_string()))?
                        .account,
                ),
                None => None,
            };
            s.providers
                .iter()
                .filter(|(account, _)| only.is_none_or(|a| a == Some(*account)))
                .cloned()
                .collect()
        };
        let tasks: Vec<_> = asked
            .into_iter()
            .map(|(account, provider)| {
                let task = tokio::spawn(async move { provider.end().await });
                (account, task)
            })
            .collect();
        let deadline = tokio::time::Instant::now() + wait;
        let mut answers = Vec::new();
        for (account, task) in tasks {
            let outcome = match tokio::time::timeout_at(deadline, task).await {
                Ok(Ok(Ok(()))) => TurnStopOutcome::Ended,
                Ok(Ok(Err(Cannot::Unsupported(why)))) => TurnStopOutcome::Unsupported(why),
                Ok(Ok(Err(Cannot::Failed(why)))) => TurnStopOutcome::Failed(why),
                Ok(Err(_)) | Err(_) => TurnStopOutcome::NoAnswer,
            };
            answers.push(TurnStop { account, outcome });
        }
        Ok(answers)
    }
}
