use std::fmt;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

const PLAYER_INVITE_DAYS: i64 = 7;

pub const PLAYER_LIMIT: &str = "player_invite_limit";
pub const REVIEW_PLAYERS: &str = "review_player_invites";

const SCHEMA: &str = "
PRAGMA foreign_keys = ON;

-- Keeps the file locked while the bot runs, so a second copy can't start.
PRAGMA locking_mode = EXCLUSIVE;
BEGIN EXCLUSIVE;
COMMIT;

CREATE TABLE IF NOT EXISTS invites (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    code       TEXT    NOT NULL COLLATE NOCASE UNIQUE,
    created_by INTEGER NOT NULL,
    by_staff   INTEGER NOT NULL,
    max_uses   INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    expires_at INTEGER,
    revoked_at INTEGER
);

CREATE TABLE IF NOT EXISTS whitelist_entries (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    mc_uname    TEXT    NOT NULL COLLATE NOCASE,
    dc_id       INTEGER NOT NULL,
    dc_uname    TEXT    NOT NULL,
    invite_id   INTEGER NOT NULL REFERENCES invites(id),
    status      TEXT    NOT NULL CHECK (status IN ('pending', 'approved', 'denied')),
    reviewed_by INTEGER,
    reviewed_at INTEGER,
    card_posted INTEGER NOT NULL DEFAULT 0,
    role_given  INTEGER NOT NULL DEFAULT 0,
    reg_date    INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE UNIQUE INDEX IF NOT EXISTS one_entry_per_mc
    ON whitelist_entries (mc_uname) WHERE status != 'denied';
CREATE UNIQUE INDEX IF NOT EXISTS one_entry_per_dc
    ON whitelist_entries (dc_id) WHERE status != 'denied';

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
INSERT OR IGNORE INTO settings (key, value)
VALUES ('player_invite_limit', 3), ('review_player_invites', 1);
";

const SELECT_INVITE: &str = "
SELECT id, code, created_by, by_staff, max_uses, expires_at,
       revoked_at IS NOT NULL AS revoked,
       COALESCE(expires_at <= unixepoch(), 0) AS expired,
       (SELECT COUNT(*) FROM whitelist_entries w WHERE w.invite_id = invites.id) AS uses
FROM invites";

const SELECT_APPLICATION: &str = "
SELECT w.id, w.mc_uname, w.dc_id, w.status, w.reviewed_by, w.reviewed_at,
       i.code, i.created_by
FROM whitelist_entries w JOIN invites i ON i.id = w.invite_id";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InviteState {
    Active,
    Revoked,
    Expired,
    UsedUp,
}

impl fmt::Display for InviteState {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Active => "active",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::UsedUp => "used up",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    Pending,
    Approved,
    Denied,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Denied => "denied",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "approved" => Some(Self::Approved),
            "denied" => Some(Self::Denied),
            _ => None,
        }
    }
}

impl ToSql for Status {
    fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
        self.as_str().to_sql(a)
    }
}

impl FromSql for Status {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::parse(value.as_str()?).ok_or(FromSqlError::InvalidType)
    }
}

/// One player's request to join, with the invite it came from.
#[derive(Debug)]
pub struct Application {
    pub id: i64,
    pub mc_uname: String,
    pub dc_id: i64,
    pub status: Status,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<i64>,
    pub code: String,
    pub invited_by: i64,
}

impl Application {
    fn from_row(r: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            mc_uname: r.get("mc_uname")?,
            dc_id: r.get("dc_id")?,
            status: r.get("status")?,
            reviewed_by: r.get("reviewed_by")?,
            reviewed_at: r.get("reviewed_at")?,
            code: r.get("code")?,
            invited_by: r.get("created_by")?,
        })
    }
}

#[derive(Debug)]
pub struct Invite {
    pub id: i64,
    pub code: String,
    pub created_by: i64,
    pub by_staff: bool,
    pub max_uses: i64,
    pub uses: i64,
    pub expires_at: Option<i64>,
    pub state: InviteState,
}

impl Invite {
    fn from_row(r: &Row) -> rusqlite::Result<Self> {
        let max_uses = r.get("max_uses")?;
        let uses = r.get("uses")?;
        let state = if r.get("revoked")? {
            InviteState::Revoked
        } else if r.get("expired")? {
            InviteState::Expired
        } else if uses >= max_uses {
            InviteState::UsedUp
        } else {
            InviteState::Active
        };
        Ok(Self {
            id: r.get("id")?,
            code: r.get("code")?,
            created_by: r.get("created_by")?,
            by_staff: r.get("by_staff")?,
            expires_at: r.get("expires_at")?,
            max_uses,
            uses,
            state,
        })
    }
}

#[derive(Debug)]
pub struct Redemption {
    pub mc_uname: String,
    pub dc_id: i64,
    pub status: Status,
    pub reg_date: i64,
}

/// An entry whose player's Discord role doesn't match the whitelist yet.
#[derive(Debug, PartialEq)]
pub struct RoleChange {
    pub entry_id: i64,
    pub dc_id: i64,
    /// Whether this entry is approved.
    pub approved: bool,
    /// Whether the player should have the role. Someone who was removed and joined
    /// again has an old entry too, and that one must not cost them the role.
    pub give: bool,
}

#[derive(Debug)]
pub enum DbError {
    UnknownCode,
    Unusable(InviteState),
    AlreadyRegistered,
    AlreadyReviewed,
    UnknownPlayer,
    NotWhitelisted,
    LimitReached(i64),
    Sqlite(rusqlite::Error),
}

impl From<rusqlite::Error> for DbError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Sqlite(err)
    }
}

/// For writes that can break the one-entry-per-player rule.
fn conflict(err: rusqlite::Error) -> DbError {
    match err.sqlite_error_code() {
        Some(ErrorCode::ConstraintViolation) => DbError::AlreadyRegistered,
        _ => err.into(),
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UnknownCode => write!(f, "That invite code doesn't exist."),
            Self::Unusable(state) => write!(f, "That invite code is {state}."),
            Self::AlreadyRegistered => {
                write!(f, "That username or Discord account is already registered.")
            }
            Self::AlreadyReviewed => write!(f, "Someone else already handled this one."),
            Self::UnknownPlayer => write!(f, "That player isn't on the whitelist."),
            Self::NotWhitelisted => write!(f, "You need to be whitelisted before inviting others."),
            Self::LimitReached(n) => write!(f, "You've used all {n} of your invites."),
            Self::Sqlite(_) => write!(f, "Something went wrong. Try again later."),
        }
    }
}

pub type Result<T> = std::result::Result<T, DbError>;

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(1))?;
        conn.execute_batch(SCHEMA)?;
        upgrade(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn redeem(&self, code: &str, mc: &str, dc_id: i64, dc_name: &str) -> Result<Status> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let invite = find_invite(&tx, code)?;
        if invite.state != InviteState::Active {
            return Err(DbError::Unusable(invite.state));
        }

        let status = if invite.by_staff || setting(&tx, REVIEW_PLAYERS)? == 0 {
            Status::Approved
        } else {
            Status::Pending
        };

        tx.execute(
            "INSERT INTO whitelist_entries (mc_uname, dc_id, dc_uname, invite_id, status)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![mc, dc_id, dc_name, invite.id, status],
        )
        .map_err(conflict)?;

        tx.commit()?;
        Ok(status)
    }

    /// Approves or denies an application, but only while it is still pending.
    pub fn review(&self, id: i64, status: Status, staff: i64) -> Result<Application> {
        let conn = self.conn.lock().unwrap();
        let changed = conn.execute(
            "UPDATE whitelist_entries
             SET status = ?2, reviewed_by = ?3, reviewed_at = unixepoch()
             WHERE id = ?1 AND status = 'pending'",
            params![id, status, staff],
        )?;
        if changed == 0 {
            return Err(DbError::AlreadyReviewed);
        }
        let app = conn.query_row(
            &format!("{SELECT_APPLICATION} WHERE w.id = ?1"),
            [id],
            Application::from_row,
        )?;
        Ok(app)
    }

    /// Takes a player off the whitelist, which frees their name and Discord account.
    /// Returns their Discord ID.
    pub fn remove_player(&self, mc: &str, staff: i64) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "UPDATE whitelist_entries
             SET status = 'denied', reviewed_by = ?2, reviewed_at = unixepoch()
             WHERE mc_uname = ?1 AND status != 'denied'
             RETURNING dc_id",
            params![mc.trim(), staff],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(DbError::UnknownPlayer)
    }

    /// Pending applications whose review card hasn't been posted yet.
    pub fn unposted_reviews(&self) -> Result<Vec<Application>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!(
            "{SELECT_APPLICATION} WHERE w.status = 'pending' AND w.card_posted = 0 ORDER BY w.id"
        ))?;
        let apps = stmt
            .query_map([], Application::from_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(apps)
    }

    pub fn mark_posted(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE whitelist_entries SET card_posted = 1 WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }

    /// Queues every pending card to be posted again. Returns how many there are.
    pub fn repost_pending(&self) -> Result<usize> {
        let conn = self.conn.lock().unwrap();
        let count = conn.execute(
            "UPDATE whitelist_entries SET card_posted = 0 WHERE status = 'pending'",
            [],
        )?;
        Ok(count)
    }

    /// Every whitelisted name, exactly as the Minecraft server sees it.
    pub fn approved_names(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT mc_uname FROM whitelist_entries WHERE status = 'approved' ORDER BY id",
        )?;
        let names = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(names)
    }

    pub fn role_changes(&self) -> Result<Vec<RoleChange>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT w.id, w.dc_id, w.status = 'approved',
                    EXISTS (SELECT 1 FROM whitelist_entries other
                            WHERE other.dc_id = w.dc_id AND other.status = 'approved')
             FROM whitelist_entries w
             WHERE w.role_given != (w.status = 'approved')
             ORDER BY w.id",
        )?;
        let changes = stmt
            .query_map([], |r| {
                Ok(RoleChange {
                    entry_id: r.get(0)?,
                    dc_id: r.get(1)?,
                    approved: r.get(2)?,
                    give: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(changes)
    }

    pub fn mark_role_changed(&self, change: &RoleChange) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE whitelist_entries SET role_given = ?2 WHERE id = ?1",
            params![change.entry_id, change.approved],
        )?;
        Ok(())
    }

    pub fn create_staff_invite(&self, staff: i64, uses: i64, days: Option<i64>) -> Result<Invite> {
        let conn = self.conn.lock().unwrap();
        insert_invite(&conn, staff, true, uses, days)
    }

    pub fn create_player_invite(&self, player: i64) -> Result<Invite> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        let whitelisted: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM whitelist_entries
                            WHERE dc_id = ?1 AND status = 'approved')",
            [player],
            |r| r.get(0),
        )?;
        if !whitelisted {
            return Err(DbError::NotWhitelisted);
        }

        let limit = setting(&tx, PLAYER_LIMIT)?;
        // Unused codes that expired or were revoked don't count.
        let spent: i64 = tx.query_row(
            "SELECT COUNT(*) FROM invites i
             WHERE created_by = ?1 AND by_staff = 0
               AND (EXISTS (SELECT 1 FROM whitelist_entries w WHERE w.invite_id = i.id)
                    OR (revoked_at IS NULL AND expires_at > unixepoch()))",
            [player],
            |r| r.get(0),
        )?;
        if spent >= limit {
            return Err(DbError::LimitReached(limit));
        }

        let invite = insert_invite(&tx, player, false, 1, Some(PLAYER_INVITE_DAYS))?;
        tx.commit()?;
        Ok(invite)
    }

    pub fn list_invites(&self, created_by: Option<i64>) -> Result<Vec<Invite>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(&format!(
            "{SELECT_INVITE} WHERE ?1 IS NULL OR created_by = ?1 ORDER BY id DESC LIMIT 15"
        ))?;
        let invites = stmt
            .query_map([created_by], Invite::from_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(invites)
    }

    pub fn invite_info(&self, code: &str) -> Result<(Invite, Vec<Redemption>)> {
        let conn = self.conn.lock().unwrap();
        let invite = find_invite(&conn, code)?;
        let mut stmt = conn.prepare(
            "SELECT mc_uname, dc_id, status, reg_date FROM whitelist_entries
             WHERE invite_id = ?1 ORDER BY id DESC LIMIT 25",
        )?;
        let users = stmt
            .query_map([invite.id], |r| {
                Ok(Redemption {
                    mc_uname: r.get(0)?,
                    dc_id: r.get(1)?,
                    status: r.get(2)?,
                    reg_date: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok((invite, users))
    }

    /// `None` leaves that field as it is.
    pub fn edit_invite(&self, code: &str, uses: Option<i64>, days: Option<i64>) -> Result<Invite> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE invites
             SET max_uses   = COALESCE(?2, max_uses),
                 expires_at = COALESCE(unixepoch() + ?3 * 86400, expires_at)
             WHERE code = ?1",
            params![code.trim(), uses, days],
        )?;
        find_invite(&conn, code)
    }

    pub fn revoke_invite(&self, code: &str) -> Result<Invite> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE invites SET revoked_at = unixepoch() WHERE code = ?1 AND revoked_at IS NULL",
            [code.trim()],
        )?;
        find_invite(&conn, code)
    }

    pub fn set_setting(&self, key: &str, value: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE settings SET value = ?2 WHERE key = ?1",
            params![key, value],
        )?;
        Ok(())
    }
}

/// Adds what databases from older versions of the bot don't have yet.
fn upgrade(conn: &Connection) -> rusqlite::Result<()> {
    let has_role_given: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM pragma_table_info('whitelist_entries')
                        WHERE name = 'role_given')",
        [],
        |r| r.get(0),
    )?;
    if !has_role_given {
        conn.execute_batch(
            "ALTER TABLE whitelist_entries ADD COLUMN role_given INTEGER NOT NULL DEFAULT 0",
        )?;
    }
    Ok(())
}

fn setting(conn: &Connection, key: &str) -> rusqlite::Result<i64> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
        r.get(0)
    })
}

fn find_invite(conn: &Connection, code: &str) -> Result<Invite> {
    conn.query_row(
        &format!("{SELECT_INVITE} WHERE code = ?1"),
        [code.trim()],
        Invite::from_row,
    )
    .optional()?
    .ok_or(DbError::UnknownCode)
}

fn insert_invite(
    conn: &Connection,
    created_by: i64,
    by_staff: bool,
    uses: i64,
    days: Option<i64>,
) -> Result<Invite> {
    let code: String = conn.query_row(
        "INSERT INTO invites (code, created_by, by_staff, max_uses, expires_at)
         VALUES (hex(randomblob(4)), ?1, ?2, ?3, unixepoch() + ?4 * 86400)
         RETURNING code",
        params![created_by, by_staff, uses, days],
        |r| r.get(0),
    )?;
    find_invite(conn, &code)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAFF: i64 = 900;
    const ALICE: i64 = 1;
    const BOB: i64 = 2;
    const CAT: i64 = 3;

    fn db() -> Db {
        Db::open(":memory:").unwrap()
    }

    #[test]
    fn only_one_copy_can_open_the_database() {
        let path = std::env::temp_dir().join(format!("kiyoshi-{}.db", std::process::id()));
        let first = Db::open(&path).unwrap();
        let second = Db::open(&path);
        assert!(matches!(second, Err(DbError::Sqlite(_))));

        drop(first);
        let after_stopping = Db::open(&path);
        std::fs::remove_file(&path).unwrap();
        assert!(after_stopping.is_ok());
    }

    /// A database where Alice is already whitelisted, so she can invite others.
    fn db_with_alice() -> Db {
        let db = db();
        let code = db.create_staff_invite(STAFF, 1, None).unwrap().code;
        db.redeem(&code, "Alice", ALICE, "alice").unwrap();
        db
    }

    #[test]
    fn staff_codes_approve_right_away_until_used_up() {
        let db = db();
        let code = db.create_staff_invite(STAFF, 2, None).unwrap().code;

        let status = db.redeem(&code, "Alice", ALICE, "alice").unwrap();
        assert_eq!(status, Status::Approved);
        db.redeem(&code.to_lowercase(), "Bob", BOB, "bob").unwrap();

        let third = db.redeem(&code, "Cat", CAT, "cat");
        assert!(matches!(third, Err(DbError::Unusable(InviteState::UsedUp))));

        let (invite, users) = db.invite_info(&code).unwrap();
        assert_eq!((invite.created_by, invite.uses), (STAFF, 2));
        assert_eq!(users.len(), 2);
    }

    #[test]
    fn a_name_or_account_can_only_register_once() {
        let db = db_with_alice();
        let code = db.create_staff_invite(STAFF, 5, None).unwrap().code;

        let same_name = db.redeem(&code, "aLICE", BOB, "bob");
        let same_account = db.redeem(&code, "Alt", ALICE, "alice");
        assert!(matches!(same_name, Err(DbError::AlreadyRegistered)));
        assert!(matches!(same_account, Err(DbError::AlreadyRegistered)));
        assert_eq!(db.invite_info(&code).unwrap().0.uses, 0);
    }

    #[test]
    fn staff_can_edit_and_revoke_codes() {
        let db = db();
        let code = db.create_staff_invite(STAFF, 1, Some(1)).unwrap().code;

        let edited = db.edit_invite(&code, Some(5), None).unwrap();
        assert_eq!(edited.max_uses, 5);
        assert!(edited.expires_at.is_some());

        db.edit_invite(&code, None, Some(-1)).unwrap();
        let expired = db.redeem(&code, "Bob", BOB, "bob");
        assert!(matches!(
            expired,
            Err(DbError::Unusable(InviteState::Expired))
        ));

        db.revoke_invite(&code).unwrap();
        let revoked = db.redeem(&code, "Bob", BOB, "bob");
        assert!(matches!(
            revoked,
            Err(DbError::Unusable(InviteState::Revoked))
        ));

        assert!(matches!(
            db.revoke_invite("NOPE"),
            Err(DbError::UnknownCode)
        ));
    }

    #[test]
    fn players_have_an_invite_limit() {
        let db = db_with_alice();
        let not_whitelisted = db.create_player_invite(BOB);
        assert!(matches!(not_whitelisted, Err(DbError::NotWhitelisted)));

        let first = db.create_player_invite(ALICE).unwrap().code;
        db.create_player_invite(ALICE).unwrap();
        db.create_player_invite(ALICE).unwrap();
        let fourth = db.create_player_invite(ALICE);
        assert!(matches!(fourth, Err(DbError::LimitReached(3))));

        // Revoking an unused code gives the invite back.
        db.revoke_invite(&first).unwrap();
        db.create_player_invite(ALICE).unwrap();

        db.set_setting(PLAYER_LIMIT, 4).unwrap();
        db.create_player_invite(ALICE).unwrap();
    }

    #[test]
    fn player_codes_wait_for_review() {
        let db = db_with_alice();
        let code = db.create_player_invite(ALICE).unwrap().code;
        let status = db.redeem(&code, "Bob", BOB, "bob").unwrap();
        assert_eq!(status, Status::Pending);

        let waiting = db.unposted_reviews().unwrap();
        assert_eq!((waiting.len(), waiting[0].invited_by), (1, ALICE));
        let id = waiting[0].id;
        db.mark_posted(id).unwrap();
        assert!(db.unposted_reviews().unwrap().is_empty());
        assert_eq!(db.repost_pending().unwrap(), 1);

        let done = db.review(id, Status::Approved, STAFF).unwrap();
        assert_eq!(
            (done.status, done.reviewed_by),
            (Status::Approved, Some(STAFF))
        );
        assert!(done.reviewed_at.is_some());

        // A second click on the old card changes nothing.
        let late = db.review(id, Status::Denied, STAFF);
        assert!(matches!(late, Err(DbError::AlreadyReviewed)));
    }

    #[test]
    fn review_can_be_turned_off() {
        let db = db_with_alice();
        let code = db.create_player_invite(ALICE).unwrap().code;
        db.set_setting(REVIEW_PLAYERS, 0).unwrap();
        let status = db.redeem(&code, "Bob", BOB, "bob").unwrap();
        assert_eq!(status, Status::Approved);
    }

    /// Applies every waiting role change and returns them as (player, give).
    fn sync_roles(db: &Db) -> Vec<(i64, bool)> {
        let changes = db.role_changes().unwrap();
        for change in &changes {
            db.mark_role_changed(change).unwrap();
        }
        changes.iter().map(|c| (c.dc_id, c.give)).collect()
    }

    #[test]
    fn only_approved_players_get_the_role() {
        let db = db_with_alice();
        assert_eq!(sync_roles(&db), [(ALICE, true)]);
        assert_eq!(sync_roles(&db), []);

        let code = db.create_player_invite(ALICE).unwrap().code;
        db.redeem(&code, "Bob", BOB, "bob").unwrap();
        assert_eq!(sync_roles(&db), []);

        let id = db.unposted_reviews().unwrap()[0].id;
        db.review(id, Status::Approved, STAFF).unwrap();
        assert_eq!(sync_roles(&db), [(BOB, true)]);

        db.remove_player("Alice", STAFF).unwrap();
        assert_eq!(sync_roles(&db), [(ALICE, false)]);
    }

    #[test]
    fn only_approved_names_reach_the_server() {
        let db = db_with_alice();
        let code = db.create_player_invite(ALICE).unwrap().code;
        db.redeem(&code, ".Bob", BOB, "bob").unwrap();
        assert_eq!(db.approved_names().unwrap(), ["Alice"]);

        let id = db.unposted_reviews().unwrap()[0].id;
        db.review(id, Status::Approved, STAFF).unwrap();
        assert_eq!(db.approved_names().unwrap(), ["Alice", ".Bob"]);

        db.remove_player("Alice", STAFF).unwrap();
        assert_eq!(db.approved_names().unwrap(), [".Bob"]);
    }

    #[test]
    fn rejoining_keeps_the_role() {
        let db = db_with_alice();
        sync_roles(&db);

        // Removed and back again before the bot could update the role.
        db.remove_player("Alice", STAFF).unwrap();
        let code = db.create_staff_invite(STAFF, 1, None).unwrap().code;
        db.redeem(&code, "Alice", ALICE, "alice").unwrap();

        assert_eq!(sync_roles(&db), [(ALICE, true), (ALICE, true)]);
        assert_eq!(sync_roles(&db), []);
    }

    #[test]
    fn older_databases_are_upgraded() {
        let path = std::env::temp_dir().join(format!("kiyoshi-old-{}.db", std::process::id()));
        let old = Connection::open(&path).unwrap();
        old.execute_batch(&SCHEMA.replace("role_given  INTEGER NOT NULL DEFAULT 0,", ""))
            .unwrap();
        old.execute_batch(
            "INSERT INTO invites (code, created_by, by_staff, max_uses) VALUES ('A', 900, 1, 1);
             INSERT INTO whitelist_entries (mc_uname, dc_id, dc_uname, invite_id, status)
             VALUES ('Alice', 1, 'alice', 1, 'approved');",
        )
        .unwrap();
        drop(old);

        let first = Db::open(&path).map(|db| sync_roles(&db));
        let second = Db::open(&path).map(|db| sync_roles(&db));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(first.unwrap(), [(ALICE, true)]);
        assert_eq!(second.unwrap(), []);
    }

    #[test]
    fn denied_entries_free_the_name() {
        let db = db_with_alice();
        let first = db.create_player_invite(ALICE).unwrap().code;
        let second = db.create_player_invite(ALICE).unwrap().code;

        db.redeem(&first, "Notch", BOB, "impostor").unwrap();
        let id = db.unposted_reviews().unwrap()[0].id;
        db.review(id, Status::Denied, STAFF).unwrap();

        db.redeem(&second, "notch", CAT, "real").unwrap();
        let undo = db.review(id, Status::Approved, STAFF);
        assert!(matches!(undo, Err(DbError::AlreadyReviewed)));
    }

    #[test]
    fn removed_players_can_join_again() {
        let db = db_with_alice();
        let code = db.create_player_invite(ALICE).unwrap().code;
        assert_eq!(db.remove_player("aLICE", STAFF).unwrap(), ALICE);

        // Removed players can't invite, and can't be removed twice.
        let invite = db.create_player_invite(ALICE);
        assert!(matches!(invite, Err(DbError::NotWhitelisted)));
        let again = db.remove_player("Alice", STAFF);
        assert!(matches!(again, Err(DbError::UnknownPlayer)));

        let status = db.redeem(&code, "Alice", ALICE, "alice").unwrap();
        assert_eq!(status, Status::Pending);
    }
}
