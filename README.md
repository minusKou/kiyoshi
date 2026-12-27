# Kiyoshi

A Discord bot that manages the whitelist of an offline-mode Minecraft server. Players join with an invite code, so staff can always see who vouched for whom.

> The bot does not talk to the Minecraft server yet. "Whitelisted" currently means saved in the bot's own database.

## Setup

1. Create a private staff channel. The bot needs View Channel, Send Messages and Embed Links in it.
2. Create a role for whitelisted players. The bot needs Manage Roles, and its own role must be above this one in the role list.
3. Create `.env` in the project root:

   | Key | Value |
   |---|---|
   | `DISCORD_TOKEN` | Bot token from the Discord Developer Portal |
   | `GUILD_ID` | Your Discord server's ID |
   | `REVIEW_CHANNEL_ID` | The private staff channel's ID |
   | `WHITELIST_ROLE_ID` | The whitelisted players' role ID |

4. Run `cargo run`. It creates `kiyoshi.db` on first start.

Nobody can join without a code, so staff start by making one for themselves.

## How joining works

1. Someone creates a code: staff with `/code create`, or a whitelisted player with `/invite create`.
2. The new player runs `/redeem` with the code and their Minecraft username.
3. Staff codes approve them right away. Player codes post a card in the staff channel, where staff press Approve or Deny. The decision is final.
4. The player gets a DM with the staff decision.

Approved players get the whitelist role, and lose it when staff remove them. The bot never touches any other role.

### Bringing in players who were here first

1. Make a shared code with `/code create uses:100 days:7`.
2. Post it where only current players can see it, and ask them to run `/redeem`.
3. Run `/code revoke` once everyone is in.
4. Move channel permissions over to the whitelist role.

## Commands

**Players**

| Command | What it does |
|---|---|
| `/redeem` | Use a code to join, with your Minecraft username |
| `/invite create` | Make a single-use code that lasts 7 days (whitelisted players only) |
| `/invite list` | Show your own codes |

**Staff: `/code` manages invite codes**

| Command | What it does |
|---|---|
| `/code create` | Make a code, with optional uses and expiry |
| `/code list` | Show the latest codes, optionally by creator |
| `/code info` | Show who made a code and who used it |
| `/code edit` | Change a code's uses or expiry |
| `/code revoke` | Disable a code but keep its history |

**Staff: `/whitelist` manages players and rules**

| Command | What it does |
|---|---|
| `/whitelist remove` | Take a player off the whitelist, so they can join again |
| `/whitelist pending` | Post the waiting review cards again |
| `/whitelist auto-approve` | Let players invited by players skip staff review (default `False`) |
| `/whitelist invite-limit` | Set how many invites each player gets (default 3) |

Staff means anyone with the Manage Server permission.

Each Discord account gets one Minecraft username. To change a name, staff remove the player and the player joins again with a new code. Removing is not a ban: any valid code lets them back in.

## Where things are

| File | Job |
|---|---|
| `src/main.rs` | Reads `.env`, opens the database, starts the bot |
| `src/handler.rs` | Receives Discord events, sends every reply, card and DM, and updates roles |
| `src/whitelist.rs` | `/redeem` and `/whitelist` |
| `src/invite.rs` | `/invite` and `/code` |
| `src/review.rs` | The review card: its look, its buttons and the DM text |
| `src/options.rs` | Small helpers for defining and reading command options |
| `src/db.rs` | All tables, SQL and rules |
| `src/presence.rs` | The bot's status |

To change a rule, start in `db.rs`. To change how something looks, start in `review.rs` or `invite.rs`.

## Working on it

- `cargo test` checks the rules without connecting to Discord.
- Only one copy of the bot can run at a time. While it runs, other programs can't open `kiyoshi.db`.
- Use one branch per feature, and merge it into `main` once it works in Discord.
- Commit messages look like `feat(invite): add expiry`. Common types are `feat`, `fix`, `docs` and `chore`.

## Next

- [ ] Give the role back to players who leave the server and return
- [ ] Give the database its own thread, so it never blocks the bot
- [ ] Sync the whitelist to the Minecraft server over RCON
