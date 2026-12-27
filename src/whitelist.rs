use serenity::all::{CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption};

use crate::db::{Db, Result, Status};
use crate::options;

pub const NAME: &str = "whitelist";

pub fn register() -> CreateCommand {
    CreateCommand::new(NAME)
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

pub fn run(cmd: &CommandInteraction, db: &Db) -> Result<String> {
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
