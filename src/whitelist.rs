use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
};

use crate::db::{Db, InviteState, Result, Status};
use crate::options;

pub const PLAYER: &str = "whitelist";
pub const STAFF: &str = "whitelist-admin";

pub fn register_player() -> CreateCommand {
    CreateCommand::new(PLAYER)
        .description("Join the whitelist with an invite code")
        .add_option(
            CreateCommandOption::new(CommandOptionType::String, "code", "Your invite code")
                .required(true),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "username",
                "Your Minecraft username",
            )
            .required(true)
            .min_length(3)
            .max_length(16),
        )
}

pub fn register_staff() -> CreateCommand {
    CreateCommand::new(STAFF)
        .description("Manage whitelisted players")
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::SubCommand,
                "remove",
                "Take a player off the whitelist",
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "username",
                    "Their Minecraft username",
                )
                .required(true),
            ),
        )
}

pub fn run_player(cmd: &CommandInteraction, db: &Db) -> Result<String> {
    let opts = cmd.data.options();
    let code = options::text(&opts, "code").unwrap_or_default();
    let username = options::text(&opts, "username").unwrap_or_default();

    if !is_valid_username(username) {
        return Ok("Usernames are 3-16 characters: letters, numbers and underscores.".into());
    }

    match db.redeem(code, username, cmd.user.id.into(), &cmd.user.name)? {
        Status::Approved => Ok(format!("`{username}` is now whitelisted.")),
        _ => Ok(format!("`{username}` was sent to staff for review.")),
    }
}

pub fn run_staff(cmd: &CommandInteraction, db: &Db) -> Result<String> {
    let (action, opts) = options::subcommand(cmd);
    let username = options::text(&opts, "username").unwrap_or_default();

    match action {
        "remove" => {
            let player = db.remove_player(username, cmd.user.id.into())?;
            let mut text = format!("`{username}` (<@{player}>) was removed from the whitelist.");

            // Their codes still work, so staff can decide whether to revoke them.
            for invite in db.list_invites(Some(player))? {
                if invite.state == InviteState::Active {
                    text += &format!("\nTheir code `{}` is still active.", invite.code);
                }
            }
            Ok(text)
        }
        _ => Ok("Unknown subcommand.".into()),
    }
}

fn is_valid_username(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_names_that_could_break_a_server_command() {
        assert!(is_valid_username("Steve_01"));
        for bad in [
            "",
            "ab",
            "has space",
            "x\nop me",
            "seventeen_letters",
            "né_e",
        ] {
            assert!(!is_valid_username(bad), "{bad}");
        }
    }
}
