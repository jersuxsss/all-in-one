use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "verify",
        about: "Verify yourself and unlock the server",
        usage: "/verify",
        example: "/verify",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move { crate::systems::verify_command(ctx).await })
}
