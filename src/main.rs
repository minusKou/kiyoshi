mod db;
mod handler;
mod presence;

use serenity::prelude::*;
use std::env;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let token = env::var("DISCORD_TOKEN").expect("Expected DISCORD_TOKEN in env");
    let intents = GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;

    let mut client = Client::builder(&token, intents)
        .event_handler(handler::Handler)
        .await
        .expect("Error creating client");

    if let Err(why) = client.start().await {
        println!("Client error: {why:?}");
    }
}
