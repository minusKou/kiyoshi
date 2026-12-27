# Kiyoshi

A Discord bot that manages the whitelist of an offline-mode Minecraft server. Players join with an invite code, so staff can always see who vouched for whom.

> The bot does not talk to the Minecraft server yet. "Whitelisted" currently means saved in the bot's own database.

## Setup

1. Create a private staff channel. The bot needs View Channel, Send Messages and Embed Links in it.
2. Create `.env` in the project root:

   | Key | Value |
   |---|---|
   | `DISCORD_TOKEN` | Bot token from the Discord Developer Portal |
   | `GUILD_ID` | Your Discord server's ID |
   | `REVIEW_CHANNEL_ID` | The private staff channel's ID |

3. Run `cargo run`. It creates `kiyoshi.db` on first start.

Nobody can join without a code, so staff start by making one for themselves.

## How joining works

1. Someone creates a code: staff with `/invite-admin create`, or a whitelisted player with `/invite create`.
2. The new player runs `/whitelist` with the code and their Minecraft username.
3. Staff codes approve them right away. Player codes post a card in the staff channel, where staff press Approve or Deny. The decision is final.
4. The player gets a DM with the staff decision.

## Commands

| Command | Who | What it does |
|---|---|---|
| `/whitelist` | Everyone | Join with a code and a Minecraft username |
| `/invite create` | Whitelisted players | Make a single-use code that lasts 7 days |
| `/invite list` | Everyone | Show your own codes |
| `/whitelist-admin remove` | Staff | Take a player off the whitelist, so they can join again |
| `/invite-admin create` | Staff | Make a code, with optional uses and expiry |
| `/invite-admin list` | Staff | Show the latest codes, optionally by creator |
| `/invite-admin info` | Staff | Show who made a code and who used it |
| `/invite-admin edit` | Staff | Change a code's uses or expiry |
| `/invite-admin revoke` | Staff | Disable a code but keep its history |
| `/invite-admin limit` | Staff | Set how many invites each player gets (default 3) |
| `/invite-admin review` | Staff | Choose if player codes need staff approval (`True`, default) or are auto-approved (`False`) |
| `/invite-admin pending` | Staff | Post the waiting review cards again |

Staff means anyone with the Manage Server permission.

Each Discord account gets one Minecraft username. To change a name, staff remove the player and the player joins again with a new code. Removing is not a ban: any valid code lets them back in.

## Where things are

| File | Job |
|---|---|
| `src/main.rs` | Reads `.env`, opens the database, starts the bot |
| `src/handler.rs` | Receives Discord events and sends every reply, card and DM |
| `src/whitelist.rs` | `/whitelist` and `/whitelist-admin` |
| `src/invite.rs` | `/invite` and `/invite-admin` |
| `src/review.rs` | The review card: its look, its buttons and the DM text |
| `src/options.rs` | Small helpers for reading command options |
| `src/db.rs` | All tables, SQL and rules |
| `src/presence.rs` | The bot's status |

To change a rule, start in `db.rs`. To change how something looks, start in `review.rs` or `invite.rs`.

## Working on it

- `cargo test` checks the rules without connecting to Discord.
- Only one copy of the bot can run at a time. While it runs, other programs can't open `kiyoshi.db`.
- Use one branch per feature, and merge it into `main` once it works in Discord.
- Commit messages look like `feat(invite): add expiry`. Common types are `feat`, `fix`, `docs` and `chore`.

## Next

- [ ] Give the database its own thread, so it never blocks the bot
- [ ] Sync the whitelist to the Minecraft server over RCON
