use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommandOption, ResolvedOption, ResolvedValue,
};

pub fn sub(name: &str, description: &str) -> CreateCommandOption {
    CreateCommandOption::new(CommandOptionType::SubCommand, name, description)
}

pub fn number(name: &str, description: &str, min: u64, max: u64) -> CreateCommandOption {
    CreateCommandOption::new(CommandOptionType::Integer, name, description)
        .min_int_value(min)
        .max_int_value(max)
}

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
