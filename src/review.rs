use serenity::all::{
    ButtonStyle, ComponentInteraction, CreateActionRow, CreateButton, CreateEmbed,
};

use crate::db::{Application, Db, Result, Status};

/// What a button does, stored in its custom_id as `review:<id>:<status>`.
pub struct Decision {
    id: i64,
    status: Status,
}

impl Decision {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let (id, status) = custom_id.strip_prefix("review:")?.split_once(':')?;
        Some(Self {
            id: id.parse().ok()?,
            status: Status::parse(status)?,
        })
    }

    pub fn apply(&self, db: &Db, staff: i64) -> Result<Application> {
        db.review(self.id, self.status, staff)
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

/// Approve and Deny while a request is waiting, then nothing: decisions are final.
pub fn buttons(app: &Application) -> Vec<CreateActionRow> {
    if app.status != Status::Pending {
        return vec![];
    }

    let button = |status: Status, label: &str, style| {
        CreateButton::new(format!("review:{}:{}", app.id, status.as_str()))
            .label(label)
            .style(style)
    };
    vec![CreateActionRow::Buttons(vec![
        button(Status::Approved, "Approve", ButtonStyle::Success),
        button(Status::Denied, "Deny", ButtonStyle::Danger),
    ])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_its_own_button_ids() {
        let decision = Decision::parse("review:12:approved").unwrap();
        assert_eq!((decision.id, decision.status), (12, Status::Approved));

        for bad in [
            "",
            "other:1",
            "review:x:denied",
            "review:1",
            "review:1:approved:denied",
        ] {
            assert!(Decision::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn buttons_disappear_after_a_decision() {
        let mut app = Application {
            id: 1,
            mc_uname: "Bob".into(),
            dc_id: 2,
            status: Status::Pending,
            reviewed_by: None,
            reviewed_at: None,
            code: "ABCD1234".into(),
            invited_by: 1,
        };
        assert_eq!(buttons(&app).len(), 1);

        for status in [Status::Approved, Status::Denied] {
            app.status = status;
            assert!(buttons(&app).is_empty());
        }
    }
}
