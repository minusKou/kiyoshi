use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
};

use crate::db::{Db, InviteState, PLAYER_LIMIT, REVIEW_PLAYERS, Result, Status};
use crate::options::{self, number, sub};

pub const PLAYER: &str = "redeem";
pub const STAFF: &str = "whitelist";

const JAVA: &str = "java";
const BEDROCK: &str = "bedrock";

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
                "edition",
                "Which Minecraft do you play?",
            )
            .required(true)
            .add_string_choice("Java (PC)", JAVA)
            .add_string_choice("Bedrock (phone, console, Windows)", BEDROCK),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "username",
                "Your Minecraft username, or your gamertag on Bedrock",
            )
            .required(true)
            .max_length(20),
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
    let typed = options::text(&opts, "username").unwrap_or_default().trim();

    let username = match options::text(&opts, "edition") {
        Some(BEDROCK) => bedrock_username(typed),
        _ => java_username(typed),
    };
    let Some(username) = username else {
        return Ok(format!(
            "`{}` doesn't look like a valid name. Check the edition and spelling.",
            typed.replace('`', "")
        ));
    };

    match db.redeem(code, &username, cmd.user.id.into(), &cmd.user.name)? {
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

fn java_username(typed: &str) -> Option<String> {
    let valid = (3..=16).contains(&typed.len())
        && typed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then(|| typed.to_string())
}

/// The name Floodgate gives a Bedrock player: a dot, then the gamertag with underscores
/// for spaces, cut to 16 characters in total.
fn bedrock_username(typed: &str) -> Option<String> {
    let gamertag = typed.trim_start_matches('.').replace('#', "");
    let valid = !gamertag.is_empty()
        && gamertag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ');
    valid.then(|| {
        let name = format!(".{}", gamertag.replace(' ', "_"));
        name.chars().take(16).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_names_follow_minecraft_rules() {
        assert_eq!(java_username("Steve_01").as_deref(), Some("Steve_01"));
        for bad in [
            "",
            "ab",
            "has space",
            "x\nAlice",
            "seventeen_letters",
            "né_e",
            ".Bob",
        ] {
            assert_eq!(java_username(bad), None, "{bad}");
        }
    }

    #[test]
    fn bedrock_names_match_what_floodgate_sends() {
        for (typed, expected) in [
            ("Cool Guy", ".Cool_Guy"),
            (".Cool_Guy", ".Cool_Guy"),
            ("Steve#1234", ".Steve1234"),
            ("Sixteen Letters1", ".Sixteen_Letters"),
        ] {
            assert_eq!(bedrock_username(typed).as_deref(), Some(expected));
        }
        for bad in ["", ".", "x\nAlice", "né_e"] {
            assert_eq!(bedrock_username(bad), None, "{bad}");
        }
    }
}
