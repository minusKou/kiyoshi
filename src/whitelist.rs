use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
};

use crate::db::{Db, InviteState, PLAYER_LIMIT, REVIEW_PLAYERS, Result, Status};
use crate::options::{self, number, sub};

pub const PLAYER: &str = "redeem";
pub const STAFF: &str = "whitelist";

pub fn register_player() -> CreateCommand {
    CreateCommand::new(PLAYER)
        .description("Use an invite code to join the Minecraft server")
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
            sub("remove", "Take a player off the whitelist").add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "username",
                    "Their Minecraft username",
                )
                .required(true),
            ),
        )
        .add_option(sub("pending", "Post the cards waiting for review again"))
        .add_option(
            sub(
                "auto-approve",
                "Choose if players invited by players skip staff review",
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "enabled",
                    "True: approved right away. False: staff review each player",
                )
                .required(true),
            ),
        )
        .add_option(
            sub(
                "invite-limit",
                "Set how many players each player can invite",
            )
            .add_sub_option(number("count", "Invites per player", 0, 50).required(true)),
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
        "pending" => Ok(format!("Reposting {} card(s).", db.repost_pending()?)),
        "auto-approve" => {
            let enabled = options::flag(&opts, "enabled").unwrap_or(false);
            db.set_setting(REVIEW_PLAYERS, (!enabled).into())?;
            Ok(match enabled {
                true => "Players invited by players are now approved right away.".into(),
                false => "Players invited by players now need staff review.".into(),
            })
        }
        "invite-limit" => {
            let count = options::int(&opts, "count").unwrap_or(3);
            db.set_setting(PLAYER_LIMIT, count)?;
            Ok(format!("Each player can now invite {count}."))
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
