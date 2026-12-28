use serenity::all::{
    ChannelId, CommandInteraction, ComponentInteraction, CreateInteractionResponse,
    CreateInteractionResponseFollowup, CreateInteractionResponseMessage, CreateMessage, GuildId,
    Http, HttpError, Interaction, RoleId, UserId,
};
use serenity::async_trait;
use serenity::model::gateway::Ready;
use serenity::prelude::*;

use crate::db::{Application, Db, DbError};
use crate::review::{self, Decision};
use crate::server_file::ServerFile;
use crate::{invite, presence, whitelist};

/// Discord's error codes for a player who left the server or deleted their account.
const PLAYER_GONE: [isize; 2] = [10007, 10013];

pub struct Handler {
    pub db: Db,
    pub guild_id: GuildId,
    pub review_channel: ChannelId,
    pub whitelist_role: RoleId,
    pub server_file: ServerFile,
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("{} is connected!", ready.user.name);
        presence::apply_custom_presence(&ctx);

        let commands = vec![
            whitelist::register_player(),
            whitelist::register_staff(),
            invite::register_player(),
            invite::register_staff(),
        ];
        if let Err(why) = self.guild_id.set_commands(&ctx.http, commands).await {
            eprintln!("Failed to register commands: {why:?}");
        }

        // Catch up on anything that failed earlier.
        self.update_server();
        self.post_reviews(&ctx).await;
        self.sync_roles(&ctx.http).await;
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        match interaction {
            Interaction::Command(cmd) => self.on_command(&ctx, cmd).await,
            Interaction::Component(press) => self.on_press(&ctx, press).await,
            _ => {}
        }
    }
}

impl Handler {
    async fn on_command(&self, ctx: &Context, cmd: CommandInteraction) {
        let result = match cmd.data.name.as_str() {
            whitelist::PLAYER => whitelist::run_player(&cmd, &self.db),
            whitelist::STAFF => whitelist::run_staff(&cmd, &self.db),
            invite::PLAYER => invite::run_player(&cmd, &self.db),
            invite::STAFF => invite::run_staff(&cmd, &self.db),
            _ => return,
        };

        // Before replying, so players can join as soon as they're told they can.
        self.update_server();

        let response = private(result.unwrap_or_else(explain));
        if let Err(why) = cmd.create_response(&ctx.http, response).await {
            eprintln!("Failed to respond: {why:?}");
        }

        self.post_reviews(ctx).await;
        self.sync_roles(&ctx.http).await;
    }

    async fn on_press(&self, ctx: &Context, press: ComponentInteraction) {
        let Some(decision) = Decision::parse(&press.data.custom_id) else {
            return;
        };

        if !review::is_staff(&press) {
            let response = private("Only staff can review requests.".into());
            if let Err(why) = press.create_response(&ctx.http, response).await {
                eprintln!("Failed to respond: {why:?}");
            }
            return;
        }

        let result = decision.apply(&self.db, press.user.id.into());
        self.update_server();
        let (response, reviewed) = match result {
            Ok(app) => {
                let card = CreateInteractionResponseMessage::new()
                    .embed(review::embed(&app))
                    .components(review::buttons(&app));
                (CreateInteractionResponse::UpdateMessage(card), Some(app))
            }
            Err(err) => (private(explain(err)), None),
        };

        if let Err(why) = press.create_response(&ctx.http, response).await {
            eprintln!("Failed to respond: {why:?}");
        }
        if let Some(app) = reviewed {
            self.sync_roles(&ctx.http).await;
            self.notify_player(ctx, &press, &app).await;
        }
    }

    /// DMs the player, and tells the staff member if that didn't work.
    async fn notify_player(&self, ctx: &Context, press: &ComponentInteraction, app: &Application) {
        let player = UserId::new(app.dc_id as u64);
        let message = CreateMessage::new().content(review::dm(app));

        if let Err(why) = player.direct_message(ctx, message).await {
            eprintln!("Failed to DM player: {why:?}");
            let note = CreateInteractionResponseFollowup::new()
                .content(format!("Saved, but I couldn't DM <@{player}>."))
                .ephemeral(true);
            if let Err(why) = press.create_followup(&ctx.http, note).await {
                eprintln!("Failed to send follow-up: {why:?}");
            }
        }
    }

    async fn post_reviews(&self, ctx: &Context) {
        let apps = match self.db.unposted_reviews() {
            Ok(apps) => apps,
            Err(why) => {
                eprintln!("Failed to load reviews: {why:?}");
                return;
            }
        };

        for app in apps {
            let card = CreateMessage::new()
                .embed(review::embed(&app))
                .components(review::buttons(&app));
            if let Err(why) = self.review_channel.send_message(&ctx.http, card).await {
                eprintln!("Failed to post review card: {why:?}");
                return;
            }
            if let Err(why) = self.db.mark_posted(app.id) {
                eprintln!("Failed to mark card as posted: {why:?}");
            }
        }
    }

    /// Tells the Minecraft server who is whitelisted.
    fn update_server(&self) {
        if let Err(why) = self.server_file.update(|| self.db.approved_names()) {
            eprintln!("Failed to update the Minecraft server's whitelist: {why}");
        }
    }

    /// Gives or removes the whitelist role for everyone it doesn't match yet.
    /// Only touches that one role, so players keep all their others.
    async fn sync_roles(&self, http: &Http) {
        let changes = match self.db.role_changes() {
            Ok(changes) => changes,
            Err(why) => {
                eprintln!("Failed to load role changes: {why:?}");
                return;
            }
        };

        for change in changes {
            let (guild, role) = (self.guild_id, self.whitelist_role);
            let player = UserId::new(change.dc_id as u64);
            let result = if change.give {
                http.add_member_role(guild, player, role, Some("Whitelisted"))
                    .await
            } else {
                http.remove_member_role(guild, player, role, Some("Not whitelisted"))
                    .await
            };

            match result {
                Ok(()) => {}
                Err(serenity::Error::Http(HttpError::UnsuccessfulRequest(why)))
                    if PLAYER_GONE.contains(&why.error.code) => {}
                Err(why) => {
                    eprintln!(
                        "Failed to change the whitelist role. The bot needs Manage Roles, and its \
                         own role must be above the whitelist role: {why:?}"
                    );
                    return;
                }
            }
            if let Err(why) = self.db.mark_role_changed(&change) {
                eprintln!("Failed to save role change: {why:?}");
            }
        }
    }
}

/// A reply only the person who used the command or button can see.
fn private(text: String) -> CreateInteractionResponse {
    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .content(text)
            .ephemeral(true),
    )
}

/// Logs database failures and returns the message to show.
fn explain(err: DbError) -> String {
    if let DbError::Sqlite(why) = &err {
        eprintln!("Database error: {why:?}");
    }
    err.to_string()
}
