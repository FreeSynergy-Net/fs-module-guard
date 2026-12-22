//! `MessageReads` on the world.

#![allow(dead_code, clippy::result_large_err)]

use super::*;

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
