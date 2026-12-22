//! The duties of the message module that the guard meets: delivery, report, decision, stop, reads.

#![allow(dead_code, clippy::result_large_err)]

use super::*;

impl MessageWorld {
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
}
