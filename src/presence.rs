use serenity::all::{Context, OnlineStatus};
use serenity::gateway::ActivityData;

pub fn apply_custom_presence(ctx: &Context) {
    let activity = ActivityData::watching("Hentai");
    ctx.set_presence(Some(activity), OnlineStatus::Idle);
}
