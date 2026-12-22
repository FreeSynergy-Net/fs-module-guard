//! `GuardAttach` and the port it hands back (`GuardWrites`).

#![allow(dead_code, clippy::result_large_err)]

use super::*;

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
pub struct WorldPort(pub(super) Arc<Shared>);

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
