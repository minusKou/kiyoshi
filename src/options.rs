use serenity::all::{CommandInteraction, ResolvedOption, ResolvedValue};

/// The subcommand's name and its options, such as `create` in `/invite create`.
pub fn subcommand(cmd: &CommandInteraction) -> (&str, Vec<ResolvedOption<'_>>) {
    match cmd.data.options().into_iter().next() {
        Some(ResolvedOption {
            name,
            value: ResolvedValue::SubCommand(opts),
            ..
        }) => (name, opts),
        _ => ("", vec![]),
    }
}

pub fn text<'a>(opts: &[ResolvedOption<'a>], name: &str) -> Option<&'a str> {
    opts.iter()
        .find(|o| o.name == name)
        .and_then(|o| match o.value {
            ResolvedValue::String(s) => Some(s),
            _ => None,
        })
}

pub fn int(opts: &[ResolvedOption], name: &str) -> Option<i64> {
    opts.iter()
        .find(|o| o.name == name)
        .and_then(|o| match o.value {
            ResolvedValue::Integer(n) => Some(n),
            _ => None,
        })
}

pub fn user_id(opts: &[ResolvedOption], name: &str) -> Option<i64> {
    opts.iter()
        .find(|o| o.name == name)
        .and_then(|o| match o.value {
            ResolvedValue::User(user, _) => Some(user.id.into()),
            _ => None,
        })
}

pub fn flag(opts: &[ResolvedOption], name: &str) -> Option<bool> {
    opts.iter()
        .find(|o| o.name == name)
        .and_then(|o| match o.value {
            ResolvedValue::Boolean(b) => Some(b),
            _ => None,
        })
}
