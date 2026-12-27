mod db;
mod handler;
mod invite;
mod options;
mod presence;
mod review;
mod whitelist;

use serenity::all::{ChannelId, GuildId};
use serenity::prelude::*;
use std::env;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let token = env::var("DISCORD_TOKEN").expect("Expected DISCORD_TOKEN in env");
    let guild_id: GuildId = env::var("GUILD_ID")
        .expect("Expected GUILD_ID in env")
        .parse()
        .expect("GUILD_ID must be a number");
    let review_channel: ChannelId = env::var("REVIEW_CHANNEL_ID")
        .expect("Expected REVIEW_CHANNEL_ID in env")
        .parse()
        .expect("REVIEW_CHANNEL_ID must be a number");

    let db = db::Db::open("kiyoshi.db")
        .expect("Failed to open database. Is another copy of the bot running?");

    let mut client = Client::builder(&token, GatewayIntents::GUILDS)
        .event_handler(handler::Handler {
            db,
            guild_id,
            review_channel,
        })
        .await
        .expect("Error creating client");

    if let Err(why) = client.start().await {
        println!("Client error: {why:?}");
    }
}
