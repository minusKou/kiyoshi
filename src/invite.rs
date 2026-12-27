use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
};

use crate::db::{Db, Invite, Result};
use crate::options::{self, number, sub};

pub const PLAYER: &str = "invite";
pub const STAFF: &str = "code";

pub fn register_player() -> CreateCommand {
    CreateCommand::new(PLAYER)
        .description("Invite a friend to the server")
        .add_option(sub("create", "Create a single-use invite code"))
        .add_option(sub("list", "Show the codes you created"))
}

pub fn register_staff() -> CreateCommand {
    CreateCommand::new(STAFF)
        .description("Manage invite codes")
        .default_member_permissions(Permissions::MANAGE_GUILD)
        .add_option(
            sub("create", "Create an invite code")
                .add_sub_option(number(
                    "uses",
                    "How many players can use it (default 1)",
                    1,
                    100,
                ))
                .add_sub_option(number(
                    "days",
                    "Days until it expires (default never)",
                    1,
                    365,
                )),
        )
        .add_option(
            sub("list", "Show the latest codes").add_sub_option(CreateCommandOption::new(
                CommandOptionType::User,
                "creator",
                "Only codes made by this person",
            )),
        )
        .add_option(sub("info", "Show who made a code and who used it").add_sub_option(code()))
        .add_option(
            sub("edit", "Change a code's uses or expiry")
                .add_sub_option(code())
                .add_sub_option(number("uses", "New total number of uses", 1, 100))
                .add_sub_option(number("days", "New expiry, in days from now", 1, 365)),
        )
        .add_option(sub("revoke", "Disable a code").add_sub_option(code()))
}

pub fn run_player(cmd: &CommandInteraction, db: &Db) -> Result<String> {
    let user_id = cmd.user.id.into();
    let (action, _) = options::subcommand(cmd);

    match action {
        "create" => Ok(describe(&db.create_player_invite(user_id)?)),
        "list" => Ok(describe_all(&db.list_invites(Some(user_id))?)),
        _ => Ok("Unknown subcommand.".into()),
    }
}

pub fn run_staff(cmd: &CommandInteraction, db: &Db) -> Result<String> {
    let (action, opts) = options::subcommand(cmd);
    let code = options::text(&opts, "code").unwrap_or_default();
    let uses = options::int(&opts, "uses");
    let days = options::int(&opts, "days");

    match action {
        "create" => {
            let invite = db.create_staff_invite(cmd.user.id.into(), uses.unwrap_or(1), days)?;
            Ok(describe(&invite))
        }
        "list" => {
            let creator = options::user_id(&opts, "creator");
            Ok(describe_all(&db.list_invites(creator)?))
        }
        "info" => {
            let (invite, users) = db.invite_info(code)?;
            let mut text = describe(&invite);
            for u in users {
                let status = u.status.as_str();
                text += &format!(
                    "\n- `{}` <@{}> {status} <t:{}:d>",
                    u.mc_uname, u.dc_id, u.reg_date
                );
            }
            Ok(text)
        }
        "edit" => Ok(describe(&db.edit_invite(code, uses, days)?)),
        "revoke" => Ok(describe(&db.revoke_invite(code)?)),
        _ => Ok("Unknown subcommand.".into()),
    }
}

fn describe(i: &Invite) -> String {
    let expiry = match i.expires_at {
        Some(t) => format!("expires <t:{t}:R>"),
        None => "never expires".into(),
    };
    format!(
        "`{}` · {} · {}/{} used · {expiry} · by <@{}>",
        i.code, i.state, i.uses, i.max_uses, i.created_by
    )
}

fn describe_all(invites: &[Invite]) -> String {
    if invites.is_empty() {
        return "No invite codes yet.".into();
    }
    invites.iter().map(describe).collect::<Vec<_>>().join("\n")
}

fn code() -> CreateCommandOption {
    CreateCommandOption::new(CommandOptionType::String, "code", "The invite code").required(true)
}
