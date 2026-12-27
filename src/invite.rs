use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
    ResolvedOption, ResolvedValue,
};

use crate::db::{Db, Invite, PLAYER_LIMIT, REVIEW_PLAYERS, Result};
use crate::options;

pub const PLAYER: &str = "invite";
pub const STAFF: &str = "invite-admin";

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
        .add_option(
            sub("limit", "Set how many players each player can invite")
                .add_sub_option(number("count", "Invites per player", 0, 50).required(true)),
        )
        .add_option(
            sub(
                "review",
                "Choose whether codes made by players need staff approval",
            )
            .add_sub_option(
                CreateCommandOption::new(
                    CommandOptionType::Boolean,
                    "enabled",
                    "True: staff approve each player. False: approved right away",
                )
                .required(true),
            ),
        )
        .add_option(sub("pending", "Post the cards waiting for review again"))
}

pub fn run_player(cmd: &CommandInteraction, db: &Db) -> Result<String> {
    let user_id = cmd.user.id.into();
    let (action, _) = subcommand(cmd);

    match action {
        "create" => Ok(describe(&db.create_player_invite(user_id)?)),
        "list" => Ok(describe_all(&db.list_invites(Some(user_id))?)),
        _ => Ok("Unknown subcommand.".into()),
    }
}

pub fn run_staff(cmd: &CommandInteraction, db: &Db) -> Result<String> {
    let (action, opts) = subcommand(cmd);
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
        "limit" => {
            let count = options::int(&opts, "count").unwrap_or(3);
            db.set_setting(PLAYER_LIMIT, count)?;
            Ok(format!("Each player can now invite {count}."))
        }
        "review" => {
            let enabled = options::flag(&opts, "enabled").unwrap_or(true);
            db.set_setting(REVIEW_PLAYERS, enabled.into())?;
            Ok(match enabled {
                true => "Codes made by players now need staff approval.".into(),
                false => "Codes made by players now approve right away.".into(),
            })
        }
        "pending" => Ok(format!("Reposting {} card(s).", db.repost_pending()?)),
        _ => Ok("Unknown subcommand.".into()),
    }
}

fn subcommand(cmd: &CommandInteraction) -> (&str, Vec<ResolvedOption<'_>>) {
    match cmd.data.options().into_iter().next() {
        Some(ResolvedOption {
            name,
            value: ResolvedValue::SubCommand(opts),
            ..
        }) => (name, opts),
        _ => ("", vec![]),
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

fn sub(name: &str, description: &str) -> CreateCommandOption {
    CreateCommandOption::new(CommandOptionType::SubCommand, name, description)
}

fn number(name: &str, description: &str, min: u64, max: u64) -> CreateCommandOption {
    CreateCommandOption::new(CommandOptionType::Integer, name, description)
        .min_int_value(min)
        .max_int_value(max)
}

fn code() -> CreateCommandOption {
    CreateCommandOption::new(CommandOptionType::String, "code", "The invite code").required(true)
}
