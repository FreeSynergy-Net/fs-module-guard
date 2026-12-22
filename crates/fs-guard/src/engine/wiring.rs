//! How the engine gets into the messenger.
//!
//! Pattern: Adapter: the core's hooks over the engine. The core holds `Route`, and the engine holds a
//! port with a weak way back, so there is no cycle. `sender_kind` takes no lock of the engine: the core
//! calls it holding its write lock, and the engine holds its own while it writes into the messenger.
//! Over the guard's own invited list because `fs-people` pins `fs-objects` v0.2.0 and this repo v0.3.0,
//! so that crate cannot be a dependency here; it is what the card lookup replaces, provisional.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use fs_kernel_interfaces::module::Refusal as DoorRefusal;
use fs_module_message_contract::{
    EngineGuard, GuardAttach, GuardWrites, ReportGate, SenderKind, SenderLookup, SenderName,
    StoreIdentity, ToolCallDecision,
};
use fs_objects::ObjectId;

use super::core::GuardEngine;
use super::store_access::View;
use crate::error::{GuardError, Refusal};
use crate::identity::id_key;
use crate::model::GuardMode;

struct Route(Arc<GuardEngine>);

#[async_trait]
impl EngineGuard for Route {
    async fn decide(
        &self,
        conversation: ObjectId,
        message: ObjectId,
        decision: ToolCallDecision,
    ) -> Result<(), DoorRefusal> {
        self.0
            .decide_call(conversation, message, &decision)
            .await
            .map_err(DoorRefusal::from)
    }

    async fn stop_conversation(&self, conversation: ObjectId) -> Result<(), DoorRefusal> {
        self.0
            .stop_conversation_now(conversation)
            .await
            .map_err(DoorRefusal::from)
    }

    async fn open_for_reports(&self, sender: &SenderName) -> ReportGate {
        // Only "not invited" leaves the program open: stopped, missing and unreadable all shut.
        match self
            .0
            .admission(sender.as_str(), self.0.config.sender_wait)
            .await
        {
            Ok(()) | Err(Refusal::NotInvited) => ReportGate::Open,
            Err(_) => ReportGate::Shut,
        }
    }
}

#[async_trait]
impl SenderLookup for Route {
    async fn sender_kind(&self, sender: &SenderName) -> SenderKind {
        match self.0.view_within(self.0.config.sender_wait).await {
            View::Doc(doc) if doc.is_invited(&id_key(sender.as_str())) => SenderKind::Ai,
            _ => SenderKind::Unknown,
        }
    }
}

impl GuardEngine {
    /// May this participant act as an invited AI? No lock: the way in must not wait for the guard's own
    /// writes. What cannot be said now is `Unavailable`: a sync stops there and loses nothing.
    pub(super) async fn admission(&self, sender: &str, wait: Duration) -> Result<(), Refusal> {
        if self.is_latched() {
            return Err(Refusal::Stopped);
        }
        match self.view_within(wait).await {
            View::Doc(doc) if doc.mode != GuardMode::Open => Err(Refusal::Stopped),
            View::Doc(doc) if doc.is_invited(&id_key(sender)) => Ok(()),
            View::Doc(_) => Err(Refusal::NotInvited),
            View::Missing => Err(Refusal::Stopped),
            View::Unreadable(_) | View::Corrupt(_) => Err(Refusal::Unavailable),
        }
    }

    /// Put this guard into the message module: `decide` and `stop` go here from now on. The module attaches it
    /// (`GuardAttach`) and hands back the write capability; a refusal (a second guard, a provider registered
    /// already, the module's own store) is fatal for the program: without it no question can be asked. Works
    /// once per guard. Without it the stop still works, and says what it could not reach.
    pub fn attach<M>(self: &Arc<Self>, module: &M) -> Result<(), GuardError>
    where
        M: GuardAttach,
        M::Port: GuardWrites + 'static,
    {
        if self.port.get().is_some() {
            return Err(GuardError::AttachRefused("attached already".into()));
        }
        let route = Arc::new(Route(self.clone()));
        let store = self.repo.store_address().map(StoreIdentity::new);
        let port = module
            .attach(route.clone(), route, store)
            .map_err(|e| GuardError::AttachRefused(e.detail().to_owned()))?;
        self.port
            .set(Box::new(port))
            .map_err(|_| GuardError::AttachRefused("attached already".into()))
    }
}
