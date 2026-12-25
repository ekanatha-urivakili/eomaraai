# Architecture: Optional Authentication & Email-Keyed Local Profiles

**Status:** Built, apart from what “As built” lists as open. Where this text and that section differ, that section counts.  
**Scope:** `eomara-core` (engine & SQLite), Web App, PWA (Desktop & Mobile), Desktop App (Tauri v2), and CLI/TUI  
**Design Principle:** *Zero-friction local-first by default; optional email identity; optional password/passkey lock; mandatory authentication on any network boundary.*

---

## As built (25 December 2026)

**Differs from the design below**

| Design | Built |
|---|---|
| Accounts from other devices | Need no setup token. They are never the administrator and never take over the open profile. At most ten in 15 minutes from one address |
| `protected` means that there is a password | It means that there is a lock. It can be a password, a passkey, or both. `locked` and `has_password` are two fields of the person |
| Passkeys only after a password | They work without one: for a new account (`/api/auth/register/passkey`), for the lock, and to confirm a sensitive change (`/api/auth/reauth/passkey`). ES256 and RS256, so Windows Hello works too. The last passkey of an account without a password cannot be removed |
| `u.recent` for a profile without a lock | Passes only at this computer. A phone may add its own passkey in the ten minutes after pairing, when the account has no password |
| Pairing code of 6 characters | 8 characters. Only the last one works, and with a lock it needs the password or a passkey first |
| `/api/auth/lock` on a locked profile | Refused with 409. Else an open browser could replace the password |
| Turning the lock off | Signs out every device and removes the password, the authenticator app and the recovery codes. Passkeys stay |
| The profile without a lock and CSRF | Also refused to requests with `Sec-Fetch-Site: cross-site` or `same-site`, also for reading, and to requests with a header of a proxy |
| Two windows with two profiles | The page sends `X-Eomara-User`. When another profile is open by now, the answer is 401 `other_profile`, and the page asks what to open |
| Commands of agents | The sandbox on macOS closes the port of the engine, also for a command with network |
| Deleting the last administrator | Makes a new, empty local profile. Before, the oldest account became the administrator |
| `schema_10.sql` | It is `schema_11.sql`, because 10 was taken |

**Not built:** merging two profiles (4.3, case B: the engine answers 409), provider keys for each person (`user_providers`, the keys are shared by all accounts), repositories in a folder for each profile, a QR code for pairing, the profile in the header of the terminal app, a warning of `eomara doctor` about a profile without a lock, and browser settings kept apart for each profile (they are replaced when the profile is loaded).

---

## 1. Executive Summary

Today, Eomara AI enforces mandatory account creation (email + password) before any feature can be used—even on `localhost` for a single owner running the Desktop app or CLI. On a fresh install, the Web/PWA/Desktop apps block on `Auth.tsx`, and the CLI fails with *"Open the app in the browser and create the first account."*

This architecture decouples **data ownership (identity)** from **access control (authentication)**:

1. **No mandatory signup or login by default:** Starting `eomarad` automatically ensures a default local profile exists. Opening the Web App, Desktop App, localhost PWA, or running any CLI command works immediately.
2. **Everything is stored against the user's email identity:** All personal state—**memory, chat history, configuration settings, images/uploads, local file access (folders), GitHub access, MCP plugins, knowledge collections, agent runs, code reviews, schedules, and audit logs**—remains strictly keyed to `users.id` (mapped 1:1 to an email ID).
3. **Seamless progressive upgrade (zero data loss):**
   - Start immediately with an anonymous local profile (`local@localhost` placeholder) **or** optionally enter an email ID (no password required) to bind all data to that email.
   - Optionally add a password, passkey, or TOTP at any time to lock the profile.
   - Optionally switch between multiple local email profiles (e.g., `personal@gmail.com` vs. `work@company.com`) on the same machine.
4. **Hard network security boundary:** Passwordless auto-access is strictly restricted to **loopback (`127.0.0.1` / `localhost` / `::1`)**. Any request arriving over **LAN HTTPS** (phone PWA) or **Cloudflare Tunnel** always requires authentication.

---

## 2. Current State (As-Is) vs. Target State (To-Be)

| Dimension | As-Is (Current System) | To-Be (Optional Auth + Email Profiles) |
|---|---|---|
| **First-run experience** | Blocked on signup screen (`Auth.tsx`); CLI fails until browser creates first user. | Instant access to Chat, Agents, Memory, Knowledge, and CLI on `localhost`. |
| **Identity model** | Every user must register `email` + Argon2id `password_hash` + `sessions` cookie. | 3 progressive states: **Anonymous Local** → **Email-Claimed (Passwordless)** → **Protected (Password/Passkey/TOTP)**. |
| **Data ownership** | 27+ tables scoped by `user_id`; `providers` and `local_models` are global. | All 27+ tables remain scoped by `user_id` (tied to the user's email); `providers` optionally scoped per-user with global fallback. |
| **Localhost requests** | Rejected with `401` unless `eomara_session` cookie or `cli.token` is present. | Auto-resolves to the active local profile if that profile is unlocked (`auth_mode != 'protected'`). |
| **Remote (LAN / Tunnel)** | Requires `eomara_session` cookie. | **Unchanged — strictly requires authentication** (password, passkey, or Mac-issued pairing session). |
| **Sensitive actions (`u.recent`)** | Requires password re-entry within last 10 minutes (`403 reauth`). | If profile has a password: unchanged. If passwordless on localhost: verified via `Here` (loopback) + explicit UI confirmation modal. |
| **CLI targeting** | `cli.token` hardcoded to first `is_admin=1` user; crashes if 0 users exist. | Works immediately on fresh DB; supports `--email <addr>`, `EOMARA_EMAIL`, and `eomara profile use <email>`. |
| **Existing users** | Existing DBs already have `users` with `password_hash`. | **100% backward-compatible:** existing passworded accounts keep `auth_mode = 'protected'` and continue requiring login unless the user explicitly turns lock off. |

---

## 3. Identity & Authentication State Machine

Every user workspace in SQLite is still a row in `users`. Instead of creating a parallel "guest" storage system, we introduce an explicit `auth_mode` on each `users` row:

```mermaid
stateDiagram-v2
    [*] --> LocalAnonymous : Fresh install (auto-seeded on daemon boot)
    LocalAnonymous --> EmailLocal : User sets email (no password)\n[In-place UPDATE users.email]
    LocalAnonymous --> Protected : User sets email + password/passkey\n[In-place upgrade]
    EmailLocal --> Protected : User enables Lock / adds password\n(Required before LAN/Tunnel access)
    Protected --> EmailLocal : User disables Lock on localhost\n(Only allowed if LAN/Tunnel off, or remote stays locked)
    EmailLocal --> EmailLocal : Switch active local email profile\n(Creates or selects another users row)
```

### The Three Profile States

| State (`users.auth_mode`) | `email` | `password_hash` | Localhost Access | LAN / Tunnel Access |
|---|---|---|---|---|
| `local_anon` | `local@localhost` (internal sentinel, `email_set = 0`) | `''` (empty) | Automatic (no login) | **Blocked** (must set email + lock/pair) |
| `email_local` | User's email (e.g., `dev@example.com`, `email_set = 1`) | `''` (empty) | Automatic (cookie remembers selected profile) | **Blocked** unless paired via Mac QR/code or upgraded to `protected` |
| `protected` | User's email (e.g., `dev@example.com`, `email_set = 1`) | Argon2id hash (non-empty) | Requires session cookie (Login / Passkey) | Requires session cookie (Login / Passkey / MFA) |

### Why Keep `users.id` (UUIDv7) as the Foreign Key Instead of Raw `email`?
- **Zero schema churn:** All 27+ existing tables already reference `users(id) ON DELETE CASCADE` and have indexes on `user_id`.
- **Instant email rename/claim:** When a user starts anonymously (`local@localhost`) and later enters `alice@example.com`, updating `users.email` in one row immediately attributes all existing chats, memories, images, folders, and GitHub connections to `alice@example.com` without rewriting a single child table.
- **Email immutability not required:** Users can correct a typo or change their email address without cascading primary-key updates across `messages`, `uploads`, `memories`, and `audit`.

---

## 4. Data Model & Storage Impact

### 4.1 Complete Feature-to-Storage Scoping Matrix

Everything requested by the user maps cleanly to `users(id)` (resolved via the user's email):

| Feature Area | Existing SQLite Tables / Files | Currently `user_id`-Scoped? | Impact of Optional Auth + Email Profiles |
|---|---|---|---|
| **Memory** | `memories`, `vectors` | Yes (`user_id`) | Fully isolated per email. No query changes needed. |
| **Chat History** | `conversations`, `messages`, `messages_fts`, `projects`, `shares`, `idempotency` | Yes (`user_id` via `conversations`) | Fully isolated per email. FTS5 search already joins `conversations.user_id`. |
| **Configuration Settings** | `users.settings` (JSON: `preferences`, `profile`, `instructions`, `voice`, `notifications`, `memory`, `wellbeing`, `sites`) | Yes (column on `users`) | Fully isolated per email. |
| **Images & Attachments** | `uploads` (BLOBs for generated/uploaded images), `files` (PDFs/docs/space files) | Yes (`user_id`) | Fully isolated per email. `/api/uploads/{id}` continues checking `user_id`. |
| **Local File Access** | `folders` (`path`, `access`, `expires_at`, `cloud_allowed`), `checkpoints`, `runs`, `run_steps`, `reviews`, `findings`, `schedules` | Yes (`user_id`) | Fully isolated per email. `UNIQUE(user_id, path)` allows different email profiles to have independent folder permissions and expirations. |
| **GitHub Access** | `github` (`login`, `method`, `box` [AES-GCM sealed token], `expires_at`) | Yes (`PRIMARY KEY(user_id)`) | Fully isolated per email. Each email profile can connect its own GitHub PAT or `gh` session. **Note:** `app.cfg.repos` (`~/Eomara projects`) should namespace cloned repos by email/hash or keep per-folder `user_id` ownership so two profiles don't collide on the same clone path. |
| **MCP Tool Servers** | `plugins`, `plugin_tools` | Yes (`user_id`) | Fully isolated per email (credentials sealed in `secret_box`). |
| **Knowledge (RAG)** | `knowledge`, `knowledge_sources`, `knowledge_pieces`, `knowledge_fts`, `knowledge_folders` | Yes (`user_id`) | Fully isolated per email. |
| **Notifications & Audit** | `notifications`, `audit`, `mails`, `job_state`, `job_listings`, `job_runs` | Yes (`user_id`) | Fully isolated per email. |
| **Cloud API Keys** | `providers` (`name`, `key_box`, `base_url`) | **No (Global today)** | **Architectural Decision:** Add optional per-user overrides (`user_providers`) or keep machine-wide with `keys.env` fallback (see §4.2). |
| **Ollama Model Toggles** | `local_models` (`name`, `enabled`) | **No (Global today)** | Keep machine-wide (reflects host RAM/GPU capacity, not personal preference). |
| **Desktop Window Prefs** | `desktop.json` (shortcut, tray, autostart, downloads) | **No (Machine file)** | Keep machine-wide (Tauri reads it before webview loads). |

### 4.2 Database Migration (`schema_10.sql`)

Following `AGENTS.md` (*"Add a new step to `MIGRATIONS` for a schema change. Never edit an old one"*), add `crates/eomara-core/data/schema_10.sql`:

```sql
-- Optional authentication & email-keyed local profiles.
-- Existing users already have passwords, so they default to 'protected' (zero breaking change).
ALTER TABLE users ADD COLUMN auth_mode TEXT NOT NULL DEFAULT 'protected'
  CHECK (auth_mode IN ('local_anon', 'email_local', 'protected'));
ALTER TABLE users ADD COLUMN email_set INTEGER NOT NULL DEFAULT 1;

-- Machine-level metadata (e.g., active default local profile for localhost & CLI).
CREATE TABLE machine_state (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

-- Optional per-email cloud provider keys (falls back to global `providers` and `keys.env`).
CREATE TABLE user_providers (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  key_box TEXT,
  base_url TEXT,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (user_id, name)
);

-- Short-lived pairing tokens for connecting a phone PWA over LAN/Tunnel without requiring a password.
CREATE TABLE pairing_codes (
  code_hash TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  expires_at TEXT NOT NULL
);
```

### 4.3 Email Claiming, Profile Switching & Data Merging Semantics

A key Principal Dev concern is preventing **split-brain data** when a user starts anonymously and later supplies an email.

1. **Case A — Claiming a new email from `local_anon` (most common):**
   - User has been chatting anonymously (`id = U_anon`, `email = 'local@localhost'`).
   - User enters `alice@example.com` (with or without a password).
   - No existing row has `email = 'alice@example.com'`.
   - **Action:** Single atomic `UPDATE users SET email = 'alice@example.com', email_set = 1, auth_mode = ? WHERE id = U_anon`.
   - **Result:** 100% of chats, memories, images, settings, folders, and GitHub connections now belong to `alice@example.com`. Zero data copied or lost.

2. **Case B — Entering an email that ALREADY exists on this machine:**
   - User has anonymous work under `U_anon`, and enters `alice@example.com` which already exists as `U_alice`.
   - If `U_alice` is `protected`, the user must authenticate as `U_alice` first (never allow unauthenticated merge into a locked account!).
   - Once verified, present an explicit choice:
     - **Switch only:** Activate `U_alice` (leaving `U_anon` untouched or discarded if empty).
     - **Merge into `alice@example.com`:** Run a single SQLite transaction moving `U_anon` rows to `U_alice`:
       - Direct `UPDATE ... SET user_id = U_alice WHERE user_id = U_anon` for `conversations`, `projects`, `files`, `uploads`, `memories`, `runs`, `reviews`, `checkpoints`, `notifications`, `audit`, `mails`, `schedules`, `job_listings`, `job_runs`.
       - Conflict-safe merge (`INSERT OR IGNORE` / rename suffix) for unique-constrained tables: `folders` (`user_id, path`), `plugins` (`user_id, name`), `knowledge` (`user_id, name`), `vectors` (`user_id, model, hash`).
       - Keep target's row for singleton tables (`github`, `job_state`) unless target has none.
       - Shallow-merge `users.settings` JSON (target wins on conflict).
       - Delete `U_anon`.

3. **Case C — Switching between multiple email profiles (`personal@` ↔ `work@`):**
   - On localhost, the active profile is tracked via an `HttpOnly; SameSite=Strict` cookie (`eomara_profile` or standard `eomara_session` bound to the profile) and `machine_state('active_local_user_id')` as fallback.
   - Switching to an `email_local` profile issues a new session cookie immediately; switching to a `protected` profile prompts for password/passkey first.

---

## 5. Backend & API Impact (`crates/eomara-core`)

### 5.1 Daemon Startup Seeding (`app.rs`)

In `App::build` (called on daemon start):
- Query `SELECT COUNT(*) FROM users`.
- If `0`: insert the default local profile:
  ```sql
  INSERT INTO users(id, email, password_hash, is_admin, auth_mode, email_set, created_at)
  VALUES (?1, 'local@localhost', '', 1, 'local_anon', 0, ?2);
  ```
  and record `machine_state('active_local_user_id', id)`.
- **Impact:** Fresh installs immediately have a valid admin `users` row before `/readyz` returns `200 OK`. Neither Desktop nor CLI will ever hit the `no-accounts` dead end.

### 5.2 Request Identity Resolution (`auth.rs`)

`FromRequestParts<S> for User` is the single chokepoint for all API routes. Updating it cleanly handles every endpoint without touching individual handlers:

```mermaid
flowchart TD
    REQ[Incoming HTTP Request] --> BEARER{Has Authorization:\nBearer cli_token?}
    BEARER -- Yes --> CLI_HDR{Has X-Eomara-Email\nheader?}
    CLI_HDR -- Yes --> LOOKUP_EMAIL[Lookup user by email\n404 if unknown]
    CLI_HDR -- No --> ACTIVE_LOCAL[Resolve active_local_user_id\nor first admin user]
    LOOKUP_EMAIL --> OK_CLI[Authenticated User\nsession: None]
    ACTIVE_LOCAL --> OK_CLI

    BEARER -- No --> COOKIE{Has valid\neomara_session cookie?}
    COOKIE -- Yes --> OK_SESS[Authenticated User\nfrom sessions JOIN users]

    COOKIE -- No --> LOCAL{Is request from_here?\nlocalhost / 127.0.0.1 / ::1\nNo LAN Peer, No Proxy headers}
    LOCAL -- No --> DENY_401[401 Unauthorized\nSign in required for remote access]
    LOCAL -- Yes --> DEFAULT_U[Load active_local_user_id]
    DEFAULT_U --> IS_LOCKED{user.auth_mode\n== 'protected'?}
    IS_LOCKED -- Yes --> DENY_401
    IS_LOCKED -- No --> OK_LOCAL[Authenticated User\nvia Local Auto-Session]
```

**Key properties of this resolution flow:**
- **Zero changes to 100+ route handlers:** Every handler taking `u: User` continues to receive a valid `User { id, email, is_admin, auth_mode, email_set, session }`.
- **Remote traffic is never auto-authenticated:** `crate::server::from_here(&parts.headers)` AND `parts.extensions.get::<ConnectInfo<Peer>>().is_none()` are already battle-tested in `host.rs`. Reusing this exact check guarantees LAN HTTPS and Cloudflare Tunnel requests always require a valid `eomara_session` cookie.
- **No cookie-less CSRF risk:** Existing `server::check()` middleware already enforces `Host` allow-list, `Origin` exact-match, and `Sec-Fetch-Site: same-origin | none` on all mutating methods (`POST`, `PUT`, `PATCH`, `DELETE`). This protects localhost endpoints even when no login cookie is required.

### 5.3 Impact on `u.recent(&app)` and `u.admin()`

Currently, `u.recent(&app)` checks `sessions.reauth_until > now()` and returns `403 code: "reauth"` if expired.

- **If `u.auth_mode == 'protected'`:** Behavior is **100% unchanged** — password re-entry within 10 minutes is required for provider keys, MCP servers on the web, TOTP/passkeys, mail reading, the email address, and account deletion. Local MCP servers (`stdio`) are added, changed and switched on only on this computer. Redeeming a pairing code does not count as entering the password.
- **If `u.auth_mode != 'protected'` (passwordless):**
  - `u.recent(&app)` MUST **never** ask for a password that doesn't exist.
  - Instead, `u.recent(&app)` verifies the request is local (`User::here`) and succeeds. From a paired phone or a tunnel it answers `403 only_here`. The UI shows a clear confirmation dialog for destructive/high-privilege actions (e.g., adding a local MCP binary or deleting profile data).
- **`u.admin()`:**
  - The default local profile is created with `is_admin = 1`.
  - If a user creates additional email profiles on their own personal Mac (`from_here`), a toggle *"Allow this profile to manage folders, models, and GitHub"* (default `true` for the owner's own profiles on localhost, `false` for guest/shared accounts) controls `is_admin`.

### 5.4 New & Updated API Endpoints (`server.rs`)

| Method | Endpoint | Auth Required | Purpose |
|---|---|---|---|
| `GET` | `/api/auth/me` | `User` (auto-resolves if local & unlocked) | Extended response includes `auth_mode`, `email_set`, `has_password`, `is_local_request`, `profiles_count`. |
| `GET` | `/api/auth/status` | **Public** | Returns `{ local_open: bool, remote_access: bool, has_accounts: bool, requires_login: bool }` so the UI knows whether to show Login, Pairing, or auto-enter. |
| `PUT` | `/api/profile/email` | `User` (`Here` if unlocked) | Claims/updates the email on the active profile (handles in-place claim vs. returns `409 merge_available` if email exists). |
| `POST` | `/api/profile/merge` | `User` (`Here`) | Merges anonymous local profile data into target email profile (requires password if target is `protected`). |
| `GET/POST` | `/api/profiles` | `Here` | Lists local email profiles on this machine; creates a new passwordless or protected email profile. |
| `POST` | `/api/profiles/{id}/switch` | `Here` | Switches active profile on localhost (sets `eomara_session` cookie + updates `active_local_user_id`; prompts password if target is `protected`). |
| `POST` | `/api/auth/lock` | `User` (`Here`) | Upgrades `local_anon`/`email_local` → `protected` by setting a password (requires valid email). Mints a session cookie. |
| `POST` | `/api/auth/unlock` | `User` (`Here` + `u.recent`) | Downgrades `protected` → `email_local` (removes password requirement on localhost). Warns if LAN/Tunnel is enabled. |
| `POST` | `/api/auth/pair` | `Here` | Generates a 5-minute single-use pairing code/QR for a phone PWA to sign into the current email profile over LAN/Tunnel. |
| `POST` | `/api/auth/pair/redeem` | **Public** (rate-limited) | Redeems a pairing code from a phone PWA and issues a standard 30-day `HttpOnly; Secure; SameSite=Strict` `eomara_session` cookie. |

---

## 6. Surface-by-Surface Impact Analysis

### 6.1 Web App (`packages/ui`)

1. **Startup & Routing (`packages/ui/src/state/app.ts` & `shell/App.tsx`):**
   - `start()` calls `GET /api/auth/me`.
   - On `localhost` with an unlocked profile, `/api/auth/me` returns `200 OK` immediately → `phase = 'ready'` → user lands directly in `ChatView` without ever seeing `Auth.tsx`.
   - If the profile is `protected` (or accessed remotely), `/api/auth/me` returns `401` → `phase = 'signed-out'` → renders `Auth.tsx`.
   - The `no-accounts` waiting phase in `App.tsx` is retired (daemon always seeds default profile).

2. **Optional Email Prompt (Non-Blocking):**
   - When `user.email_set === false` (`local_anon`), show a subtle, dismissible banner or sidebar chip in `AccountMenu.tsx`: *"Local profile — Add your email to label & organize your data"*.
   - Clicking opens a lightweight modal (just an Email input—no password required) calling `PUT /api/profile/email`.

3. **`AccountMenu.tsx` (Sidebar Footer):**
   - Displays the user's `email` (or `"Local profile"` if `email_set === false`) + lock status badge (unlocked vs. password-protected).
   - Menu actions:
     - **Set / Change email** (when `local_anon` or `email_local`)
     - **Switch profile** (if multiple local email profiles exist, or "+ New profile")
     - **Add password lock** (when unlocked) / **Lock & Sign out** (when `protected`)
   - For passwordless profiles, remove the confusing *"Sign out"* button (since signing out would immediately auto-enter on localhost anyway); replace with *"Switch profile"* and *"Add password lock"*.

4. **`Security.tsx` & `Settings.tsx`:**
   - **Security page** adapts cleanly to `user.auth_mode`:
     - When unlocked: shows *"Sign-in lock is off (localhost only)"* with an **"Enable password lock"** CTA, and explains that remote phone access requires either a password lock or a pairing code. Hides "Change password", "TOTP", and "Passkeys" until a password/lock is enabled (or allows enabling passkey directly).
     - When locked (`protected`): shows the full existing Security UI (change password, passkeys, TOTP, recovery codes, signed-in devices, plus a **"Turn off localhost lock"** option).
   - **Data isolation in `localStorage`:**
     - Currently `packages/ui/src/state/app.ts` stores UI prefs under a single key `'eai.prefs'`.
     - **Change:** Namespace local cache keys by user ID (`eai.prefs.<user_id>`) so switching between `personal@` and `work@` profiles does not flash or bleed theme/font/model preferences.

5. **`Auth.tsx`:**
   - Still used whenever `phase === 'signed-out'` (protected accounts or remote LAN/Tunnel access).
   - Adds a **"Pair with Mac"** tab (enter 6-character code or open QR link) for remote phone PWAs whose Mac profile is passwordless.

---

### 6.2 PWA App (Desktop PWA & Mobile/Phone PWA)

The PWA (`packages/ui/src/sw.ts` + `pwa.ts`) runs in two distinct network contexts that must be handled differently:

| PWA Deployment Context | Origin | Auth Behavior | Service Worker (`sw.ts`) Impact |
|---|---|---|---|
| **Desktop PWA** (Chrome "Install app" / Safari "Add to Dock" on the Mac/PC) | `http://localhost:5310/app/` | **Zero-friction auto-access** (same as Web App on localhost). | Unchanged: caches only static build shell (`eai-app-<version>`), never `/api/*`. |
| **Phone / Tablet PWA (Home Wi-Fi)** | `https://my-mac.local:5343/app/` | **Authentication required** (`ConnectInfo<Peer>` is present; not `from_here`). | Unchanged: network-first for navigation, offline fallback shows *"Your Mac cannot be reached"*. |
| **Phone / Tablet PWA (Cloudflare Tunnel)** | `https://chat.example.com/app/` | **Authentication required** (`CF-Connecting-IP` / non-local `Host`). | Unchanged: Cloudflare Access page can still intercept before app loads. |

#### Phone PWA Pairing Flow (Bridging Passwordless Mac → Authenticated Phone)

If the user keeps their Mac passwordless (`email_local`) and later opens the PWA on their iPhone over LAN HTTPS (`scripts/https.sh`), they shouldn't be forced to invent a password just to connect their own phone:

```mermaid
sequenceDiagram
    participant Mac as Mac Web/Desktop App (localhost)
    participant Daemon as eomarad
    participant Phone as Phone PWA (https://my-mac.local:5343)

    Mac->>Daemon: POST /api/auth/pair (Here check passes)
    Daemon->>Daemon: Generate 32-byte token + 6-char code\nStore sha256 in pairing_codes (TTL 5 min)
    Daemon-->>Mac: { code, qr_url: "https://my-mac.local:5343/app/pair#<token>" }
    Note over Mac: Displays QR code & 6-char code
    Phone->>Daemon: POST /api/auth/pair/redeem { token / code }
    Daemon->>Daemon: Verify hash & TTL, DELETE code (single-use)\nINSERT INTO sessions (30-day HttpOnly Secure cookie)
    Daemon-->>Phone: 200 OK + Set-Cookie: eomara_session=...; Secure; HttpOnly; SameSite=Strict
    Phone->>Daemon: GET /api/auth/me (with cookie)
    Daemon-->>Phone: 200 OK { email: "user@example.com", ... }
```

- **Security:** Even though the Mac is passwordless, the phone receives a real, revocable session row in `sessions` (visible and revocable under *Settings → Signed-in devices*).
- **Cache Cleanup on Profile Switch:** Just like `signOut()` today clears `eai-app-*` caches if desired, switching profiles clears in-memory Zustand/store state (`beforeLeaving` hooks) so no messages or images from Profile A ever linger in the DOM of Profile B.

---

### 6.3 Desktop App (Tauri v2 — `apps/desktop`)

Today, `apps/desktop/src-tauri/src/main.rs` is a thin native shell that:
1. Checks `/readyz` on `localhost:5310`; if not running, spawns bundled `eomara serve`.
2. Opens a `WebviewWindow` pointed at `http://localhost:5310/app/`.
3. Gives the page **zero Tauri IPC privileges** (strictly identical security boundary to a browser).

#### Impact on Desktop App
- **Instant First Launch:** Download `.dmg` / `.exe` → double-click → `eomara serve` boots and auto-seeds `local_anon` → `/readyz` returns `200` → WebView loads `http://localhost:5310/app/` → **lands directly in Chat**. No registration form, no password creation, no friction.
- **Passkey Limitation Eliminated:** As documented in `docs/STATUS.md`, unsigned macOS Tauri apps cannot reliably use Apple Passkeys. Making login optional removes this pain point for desktop users entirely.
- **Shared State with Browser & CLI:** Because Desktop talks to the same `eomarad` SQLite DB (`~/.local/share/eomara/eomara.db` on macOS, `%LOCALAPPDATA%\EomaraAI\data\eomara.db` on Windows), setting an email in the Desktop app immediately updates `active_local_user_id`, so opening the Web App or running the CLI automatically sees the exact same email profile, chats, memory, folders, and GitHub connection.
- **Tauri WebView Cookie Persistence:**
  - When a user switches email profiles or locks a profile, the Tauri WebView stores the `eomara_session` cookie in its native WebKit/WebView2 cookie jar (persists across restarts).
  - If the user has **not** locked their profile, even if WebView cookies are cleared, `localhost` auto-resolves to `active_local_user_id`.
- **`desktop.json` (`prefs::desktop_get/put`):** Remains machine-level (shortcut, menu bar icon, start at login, download prompt), editable by any local admin profile via `Here`.

---

### 6.4 CLI & TUI (`crates/eomara-daemon`)

Today (`crates/eomara-daemon/src/main.rs` and `crates/eomara-core/src/auth.rs:80-91`):
- `Api::new()` reads `~/.local/share/eomara/cli.token` and sends `Authorization: Bearer <cli.token>`.
- The engine resolves `cli.token` to `SELECT ... FROM users WHERE is_admin=1 ORDER BY created_at LIMIT 1`, failing if no user exists.

#### Impact on CLI & TUI

1. **Zero-Friction Fresh Install:**
   - Running `eomara serve` followed by `eomara chat`, `eomara ask`, `eomara memory`, `eomara knowledge`, or `eomara review` works immediately without ever opening a browser.

2. **Email Profile Selection & Precedence:**
   Add a global flag `--email <EMAIL>` and env var `EOMARA_EMAIL` to `Cli` in `crates/eomara-daemon/src/main.rs`, transmitted via a new header `X-Eomara-Email` alongside `Authorization: Bearer <cli.token>`.

   **Resolution order (highest to lowest priority):**
   1. `--email <addr>` CLI flag (e.g., `eomara --email work@corp.com review --staged`)
   2. `EOMARA_EMAIL` environment variable (ideal for per-project `.envrc` / direnv)
   3. Engine's `machine_state('active_local_user_id')` (synced with whatever profile is active in Web/Desktop)
   4. Fallback: first `is_admin=1` user in `users`

3. **New CLI Subcommands:**
   ```bash
   # Manage email identity & local profiles
   eomara profile                      # Show active email, auth_mode, and data counts
   eomara profile set-email you@me.com # Claim/set email on current local profile (no password)
   eomara profile list                 # List all local email profiles on this machine
   eomara profile use work@corp.com    # Switch active default profile for CLI & localhost
   eomara profile new work@corp.com    # Create a new isolated email profile

   # Optional authentication lock management
   eomara auth lock                    # Prompt for password to lock current profile
   eomara auth unlock                  # Remove password lock (localhost only)
   eomara auth pair                    # Print 6-char pairing code & URL for phone PWA
   ```

4. **TUI (`crates/eomara-daemon/src/tui.rs`) & Standalone Mode:**
   - TUI header bar displays the active email (or `local`) so the user always knows which memory/history context they are in.
   - `eomara review --standalone` (in-memory DB) continues inserting its ephemeral `one` user with `auth_mode = 'local_anon'`—unchanged.
   - `eomara mcp-serve --folder / --knowledge`: accepts `--email <addr>` so external MCP clients (Claude Desktop, Cursor, LangGraph) query the intended email profile's folders/knowledge collections.

5. **`eomara doctor` (`doctor.rs`):**
   - Add a security health check: warn if `EOMARA_LAN_URL` or `EOMARA_TUNNEL_URL` is configured while the active profile is `local_anon` (reminding the user to set an email and either lock or pair their phone).

---

### 6.5 Side-Effect Note: VS Code Extension (`apps/vscode`)

Although not the primary focus of this request, the VS Code extension uses both:
- `cli.token` over `127.0.0.1` for sidebar agent/review API calls → automatically benefits from the fresh-install fix and can optionally pass `X-Eomara-Email` from a VS Code setting (`eomara.profileEmail`).
- An embedded WebView tab (`Open the Whole App in the Editor`) loading `http://localhost:5310/app/` → automatically skips the login screen when the local profile is unlocked!

---

## 7. Security & Threat Model Analysis

Removing mandatory login on `localhost` changes the threat model on the local machine. Below is the Principal Dev risk assessment and mitigation plan:

| Threat | Risk Level | Mitigation in This Architecture |
|---|---|---|
| **Cross-Site Request Forgery (CSRF) from a malicious browser tab** | High (if unmitigated) | Already mitigated by `server::check()`: strict `Host` allow-list (`localhost`/`127.0.0.1`), `Origin` exact-match, and `Sec-Fetch-Site: same-origin \| none` on all non-GET/HEAD/OPTIONS requests. **Must add regression tests** proving cross-origin POSTs fail with `403` even in `local_anon`/`email_local` mode. |
| **DNS Rebinding attack against `localhost:5310`** | High (if unmitigated) | Already mitigated by `server::check()` rejecting any `Host` header not in `localhost`, `127.0.0.1`, `::1`, or `EOMARA_HOSTS` (`421`). |
| **Unauthorized LAN / Tunnel access when passwordless** | **Critical** | `FromRequestParts for User` **never** auto-authenticates when `ConnectInfo<Peer>` is present or `!from_here(&headers)`. Remote traffic ALWAYS requires a valid `eomara_session` cookie (via password, passkey, or Mac-issued pairing code). |
| **Local process on the same OS account accessing API** | Low–Medium | On a single-user OS account, any process running as the user can already read `~/.local/share/eomara/cli.token` and `eomara.db` (`0600`). Users on shared OS accounts can run `eomara auth lock` (or enable Password Lock in Security settings) to restore full Argon2id + cookie gating on localhost. |
| **Privilege escalation into a locked profile** | High (if unmitigated) | Switching to or merging into a `protected` profile ALWAYS requires verifying that profile's password/passkey first. `X-Eomara-Email` is only honored when paired with the `0600` `cli.token`. |
| **GitHub repo path collision between two email profiles** | Medium | Currently `app.cfg.repos` clones into `~/Eomara projects/<owner>/<repo>`. When multiple email profiles exist, namespace clones into `~/Eomara projects/<profile-slug>/<owner>/<repo>` (or keep legacy path for primary profile) so Profile A's git credentials/worktree never collide with Profile B. |
| **Sensitive actions without `u.recent` password check** | Medium | When unlocked, `Here` (loopback-only) is still strictly enforced for local commands, file edits, GitHub, Pilot, and MCP servers, and the UI requires explicit user confirmation dialogs. |

---

## 8. Migration, Backward Compatibility & Rollout Plan

### Backward Compatibility Guarantee
- **Existing installations (already have accounts):** `schema_10.sql` defaults `auth_mode = 'protected'` and `email_set = 1` for all pre-existing rows. Existing users keep their exact login behavior and data; they can optionally turn off the localhost lock in *Settings → Security* if they want passwordless local access.
- **Fresh installations:** Daemon seeds `local_anon` automatically; user lands directly in the app.
- **Existing automated tests (`crates/eomara-core/tests` & `packages/ui` Playwright e2e):**
  - Existing auth tests that register a user and test `401` when logged out will need a small adjustment: either test against a `protected` user (registering sets `auth_mode = 'protected'`, which immediately enforces `401` without a cookie!) or test with simulated remote headers.
  - Because `POST /api/auth/register` creates a `protected` user and updates `active_local_user_id` (or when any user registers via the auth flow), existing multi-user isolation tests (`another person's row is a 404`) continue to hold identically.

### Recommended Phased Implementation

| Phase | Scope | Verification Criteria |
|---|---|---|
| **Phase 1: Core DB & Auth Engine** | `schema_10.sql`, auto-seeding in `App::build`, updated `FromRequestParts for User`, `u.recent` passwordless handling, `X-Eomara-Email` header support, `/api/auth/status`, `/api/profile/*`, `/api/profiles/*`, `/api/auth/lock\|unlock`. | Unit & API tests for: fresh boot auto-access, remote `401` enforcement, CSRF `403` when unlocked, email claim in-place, multi-email merge, locked-profile protection. |
| **Phase 2: Web App & Desktop App UI** | Update `state/app.ts` (`start`, `localStorage` namespacing), `AccountMenu.tsx`, `Security.tsx`, `Auth.tsx`, optional email claim modal, profile switcher. Verify in Tauri Desktop app. | Vitest unit tests, Playwright E2E for zero-friction first launch + email claim + optional lock + profile switching; manual check in browser & Desktop window. |
| **Phase 3: CLI & TUI** | Add `--email` / `EOMARA_EMAIL`, `eomara profile` & `eomara auth` subcommands, TUI profile indicator, `eomara doctor` remote-access check, `mcp-serve --email`. | CLI integration tests on fresh temp `EOMARA_DATA` (no browser needed) + multi-email isolation test. |
| **Phase 4: Phone PWA Pairing & Per-User Providers** | `/api/auth/pair` + `/api/auth/pair/redeem`, QR code UI in Settings, `Auth.tsx` pairing tab, optional `user_providers` per-email API key overrides, GitHub repo path namespacing for secondary profiles. | API tests for single-use 5-min pairing codes + rate limiting; browser & LAN HTTPS verification. |

---

## 9. Open Decisions for Owner Sign-Off

Before implementation starts, confirm these 3 design choices:

1. **Cloud API Keys (`providers` table):** Should Anthropic/OpenAI/Gemini keys be **shared across all email profiles on the machine** (current behavior, simpler for one owner with personal + work profiles) or **isolated per email profile** (`user_providers` with `keys.env` fallback)?
   - *Recommendation:* `user_providers` per email with fallback to `keys.env` — allows separate personal vs. work API billing keys while keeping `.env` setup effortless.
2. **Onboarding UX on First Launch:** When a brand-new user opens Eomara for the first time, should they:
   - *(A) Recommended:* Land **directly in Chat** with a subtle, non-blocking prompt in the sidebar/banner to optionally add their email.
   - *(B)* See a single-field *"Enter your email to begin (optional — Skip)"* welcome card before Chat.
3. **Default `is_admin` for Additional Local Email Profiles:** If you add a second email profile on your Mac (e.g., `work@company.com`), should it default to `is_admin = 1` (can manage folders, GitHub, and models) or `is_admin = 0` (chat/memory/knowledge only)?
   - *Recommendation:* Default `is_admin = 1` when created locally (`from_here`) with a checkbox to make it a restricted profile if sharing the machine with someone else.
