use serenity::async_trait;
use serenity::model::gateway::Ready;
use serenity::prelude::*;

use crate::presence;

pub struct Handler;

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("{} is connected!", ready.user.name);
        presence::apply_custom_presence(&ctx);
    }
}
