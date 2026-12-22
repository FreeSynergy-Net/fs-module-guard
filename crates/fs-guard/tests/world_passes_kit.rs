//! The guard's own message world is a real implementor of the contract: it passes the contract's kit rows.
//!
//! Pattern: Test Kit run on the guard's fake (advisor rule: the same rows the message module runs).

mod common;

use async_trait::async_trait;
use common::MessageWorld;
use fs_module_message_contract::StoreIdentity;
use fs_module_message_contract::conformance::{
    AttachHarness, check_attach, check_reads, check_writes,
};

struct Harness;

#[async_trait]
impl AttachHarness for Harness {
    type Module = MessageWorld;

    async fn fresh(&self) -> MessageWorld {
        MessageWorld::default()
    }

    fn own_store(&self, _: &MessageWorld) -> StoreIdentity {
        MessageWorld::own_store()
    }

    async fn register_provider(&self, module: &MessageWorld) {
        let account = module.add_account("kit@x");
        module.register_provider(account.id, std::sync::Arc::new(Idle));
    }
}

struct Idle;

#[async_trait]
impl common::Turns for Idle {}

#[tokio::test]
async fn the_world_passes_the_attach_kit() {
    check_attach(&Harness).await;
}

#[tokio::test]
async fn the_world_passes_the_read_kit() {
    let world = MessageWorld::default();
    let account = world.add_account("kit@x");
    let mut conversation = None;
    for _ in 0..7 {
        conversation = Some(world.deliver(&account, "someone@x", vec![]).await.0);
    }
    check_reads(&world, conversation.unwrap()).await;
}

#[tokio::test]
async fn the_worlds_port_passes_the_write_kit() {
    use fs_module_message_contract::GuardAttach;
    use fs_module_message_contract::conformance::{FakeGuard, FakeLookup};
    let world = MessageWorld::default();
    let port = world
        .attach(
            std::sync::Arc::new(FakeGuard),
            std::sync::Arc::new(FakeLookup),
            None,
        )
        .unwrap();
    check_writes(&port).await;
}
