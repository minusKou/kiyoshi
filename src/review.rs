use serenity::all::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
};

use crate::db::{Application, Db, Result, Status};

/// What a button does, stored in its custom_id as `review:<id>:<from>:<to>`.
pub struct Decision {
    id: i64,
    from: Status,
    to: Status,
}

impl Decision {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let mut parts = custom_id.strip_prefix("review:")?.split(':');
        Some(Self {
            id: parts.next()?.parse().ok()?,
            from: Status::parse(parts.next()?)?,
            to: Status::parse(parts.next()?)?,
        })
    }

    pub fn apply(&self, db: &Db, staff: i64) -> Result<Application> {
        db.review(self.id, self.from, self.to, staff)
    }
}

pub fn is_staff(press: &ComponentInteraction) -> bool {
    press
        .member
        .as_ref()
        .and_then(|m| m.permissions)
        .is_some_and(|p| p.manage_guild())
}

pub fn embed(app: &Application) -> CreateEmbed {
    let (title, color) = match app.status {
        Status::Pending => ("Whitelist request", 0xF5A623),
        Status::Approved => ("Approved", 0x2ECC71),
        Status::Denied => ("Denied", 0xE74C3C),
    };

    let mut embed = CreateEmbed::new()
        .title(title)
        .color(color)
        .field("Minecraft", format!("`{}`", app.mc_uname), true)
        .field("Discord", format!("<@{}>", app.dc_id), true)
        .field(
            "Invited by",
            format!("<@{}> with `{}`", app.invited_by, app.code),
            true,
        );
    if let (Some(staff), Some(at)) = (app.reviewed_by, app.reviewed_at) {
        embed = embed.field("Reviewed by", format!("<@{staff}> on <t:{at}:f>"), true);
    }
    embed
}

/// What the player is told after a decision.
pub fn dm(app: &Application) -> String {
    format!(
        "Your whitelist request for `{}` was {}.",
        app.mc_uname,
        app.status.as_str()
    )
}

/// The buttons that make sense for the current status.
pub fn buttons(app: &Application) -> Vec<CreateActionRow> {
    let button = |to: Status, label: &str, style| {
        let custom_id = format!("review:{}:{}:{}", app.id, app.status.as_str(), to.as_str());
        CreateButton::new(custom_id).label(label).style(style)
    };

    let mut row = vec![];
    if app.status != Status::Approved {
        row.push(button(Status::Approved, "Approve", ButtonStyle::Success));
    }
    if app.status != Status::Denied {
        row.push(button(Status::Denied, "Deny", ButtonStyle::Danger));
    }
    vec![CreateActionRow::Buttons(row)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_its_own_button_ids() {
        let decision = Decision::parse("review:12:pending:approved").unwrap();
        assert_eq!(decision.id, 12);
        assert_eq!(decision.from, Status::Pending);
        assert_eq!(decision.to, Status::Approved);

        for bad in [
            "",
            "other:1",
            "review:x:pending:denied",
            "review:1:pending",
            "review:1:pending:op",
        ] {
            assert!(Decision::parse(bad).is_none(), "{bad}");
        }
    }
}
