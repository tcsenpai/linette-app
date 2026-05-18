# Linette

Floating sphere desktop client for chatting with a Telegram-based agent (e.g., Hermes).

Lives in the corner of your screen as an always-on-top orb. Click to expand into a chat panel; right-click for a menu. Talks to Telegram as your own user account via MTProto, so it can DM bot agents that ignore other bots.

> **Status:** MVP. macOS only (works on Apple Silicon; untested on Intel).

## Features

- Floating animated orb (transparent, always-on-top, drag-to-move)
- Smooth tween between collapsed orb and expanded chat panel
- MTProto user-account login (phone → code → optional 2FA)
- Send/receive **text, images, videos, audio, voice notes, documents, stickers, GIFs**
- Drag-drop files, paste images from clipboard, attach picker
- Encrypted local message history (SQLCipher)
- Native macOS notifications on new messages
- Internal "breathing" animation on idle, pulse on unread
- Right-click context menu (open/close, sign out, quit)

## Stack

- **Frontend:** SvelteKit (Svelte 5) + TypeScript + Vite
- **Backend:** Rust + Tauri 2
- **Telegram:** [`grammers-client`](https://github.com/Lonami/grammers) (MTProto)
- **Persistence:** SQLite via `rusqlite` with bundled SQLCipher
- **Build:** `bun` for the JS side, `cargo` for the Rust side

## Setup

### 1. Get Telegram API credentials

Visit <https://my.telegram.org/apps>, create an app, copy `api_id` and `api_hash`.

### 2. Configure

```bash
cp .env.example .env
# edit .env and fill in TG_API_ID and TG_API_HASH
```

### 3. Install dependencies

```bash
bun install
```

### 4. Run

```bash
bun run tauri dev
```

First launch: enter your phone number, the login code Telegram sends to your other sessions, and (if enabled) your two-factor cloud password. Then pick the Hermes username (`@hermes_agent_bot` or similar) and start chatting.

### 5. Build a release

```bash
bun run tauri build
```

Output lands in `src-tauri/target/release/bundle/`.

## Where things live

```
.env                       # API credentials (gitignored)
src/                       # Svelte frontend
  routes/+page.svelte      # main shell: sphere ↔ panel switcher
  lib/Sphere.svelte        # animated orb
  lib/Chat.svelte          # message list + composer (drop/paste/attach)
  lib/Setup.svelte         # phone/code/2FA/chat wizard
  lib/ContextMenu.svelte   # right-click menu
  lib/MessageMedia.svelte  # image/video/audio/file renderer
  lib/api.ts               # Tauri command wrappers
  app.css                  # design tokens
src-tauri/
  src/lib.rs               # Tauri commands, state, polling loop
  src/telegram.rs          # grammers MTProto client wrapper
  src/db.rs                # SQLCipher schema + queries
  src/config.rs            # file-based config + key storage
  capabilities/            # Tauri permission scopes
  tauri.conf.json          # window config, asset protocol scope
  build.rs                 # reads .env into rustc-env at build time
```

App data (per-user, on macOS):

```
~/Library/Application Support/sh.discus.linette/
  linette.db        # encrypted message history
  db.key            # 32-byte hex SQLCipher key (perms 0600)
  prefs.json        # notif mode, chat_id, etc.
  tg.session        # grammers Telegram session
  media/            # downloaded + outgoing files
```

## Security notes

- Telegram API id/hash are app-level identity; they're build-time `env!()` constants from `.env` and not user secrets.
- SQLite is encrypted with a random 32-byte key generated on first run. The key sits in `db.key` with permissions `0600`. **The key file is not encrypted at rest** — full-disk encryption (FileVault) is your protection there.
- The Telegram session token (`tg.session`) gives full access to your account. Treat it like a password.
- `.env` is gitignored. Don't commit it.

## Caveats / TODO

- macOS-only by design choices (transparent always-on-top window config tuned for it). Cross-platform possible but not validated.
- No native menu bar / dock-hide toggle yet (`LSUIElement` deferred).
- No markdown rendering in messages (raw text only).
- Single chat at a time (Hermes); not a generic Telegram client.

## License

MIT
