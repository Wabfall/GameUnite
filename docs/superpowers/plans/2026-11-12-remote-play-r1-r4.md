# Remote play R1 to R4: playing the PC's games through Moonlight, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On a Mac, a Linux machine, a Steam Deck, an Android device or another Windows PC, the main PC's games appear with a Moonlight badge; one press wakes the PC, starts the game there and opens the stream; when the game ends, the stream closes and GameUnite comes back with the session card. Later, installs on the PC can be started and followed from the client.

**Architecture:** A new crate `gu-link` holds the protocol types, a small HTTPS server for the host and a client. **R1 (host)**: the server is announced on the LAN through mDNS, pairs clients with a 6-digit code, serves the shared library and images, accepts "play" and "quit", and reports status; GameUnite registers one "GameUnite" application in Apollo/Sunshine whose command, `gameunite --stream-session`, is a thin process that asks the running GameUnite to play the requested game and waits for it to end, so the stream lasts exactly as long as the game. **R2 (desktop clients)**: pairing screen, host library imported into the client's library as remote games, a `Remote` launch plan (wake, play request, Moonlight with the "GameUnite" app, follow Moonlight, session card), badge and "Play here / Play on <host>". **R3**: the same on Android through Moonlight's intent. **R4**: downloads on the host shown and started from the client. Spec: `docs/superpowers/specs/2026-11-12-installs-and-remote-play-design.md` section 3; mockup: Claude canvas "GameUnite installs and remote play" (screen 4).

**Tech Stack:** Rust (`axum` + `tokio` + `rustls`/`axum-server` for the host, `reqwest` with a pinned certificate for the client, `mdns-sd`, `rcgen`, `wol-rs` or a few lines of UDP for Wake-on-LAN), Tauri 2, Svelte 5.

**Prerequisite:** standalone S4 (PC games), S0 (system ids shared by host and client). R2 needs macOS M1 or Linux L1 for those clients (a second Windows PC works right after R1). R3 needs Android A1. R4 needs installs D1. Branches `remote-r1` … `remote-r4`.

**Security rules for the whole plan:** off by default on the host; TLS everywhere with the host's certificate pinned by the client at pairing; every request but `/v1/info` and the pairing ones needs the client's token; pairing codes expire after 2 minutes and allow 5 attempts; the host lists paired devices and can revoke one; nothing in the protocol carries store tokens, account keys or file paths outside the shared library; logs never print tokens.

---

## File structure

```
crates/gu-link/Cargo.toml
crates/gu-link/src/lib.rs            protocol types (Info, LibraryItem, PlayRequest, Status, DownloadsView)
crates/gu-link/src/pairing.rs        codes, attempts, tokens, paired devices store
crates/gu-link/src/server.rs         axum routes (host)
crates/gu-link/src/client.rs         reqwest client with a pinned certificate
crates/gu-link/src/mdns.rs           announce and browse `_gameunite._tcp`
crates/gu-link/src/cert.rs           self-signed certificate and fingerprint
crates/gu-link/src/wake.rs           Wake-on-LAN packet
crates/gu-app/src/remote_host.rs     what the host shares, play/quit through the existing play flow
crates/gu-app/src/remote_client.rs   paired hosts, library sync into the client library, Remote plan
crates/gu-app/src/apollo.rs          the "GameUnite" app in Apollo/Sunshine apps.json
crates/gu-app/src/moonlight.rs       finding and starting Moonlight per platform
crates/gu-app/src/settings.rs        RemoteSettings
crates/gu-library/migrations/00NN_remote.sql  remote games columns
src-tauri/src/remote.rs              server lifetime, local session endpoint, events
src-tauri/src/main.rs                `--stream-session` handled before Tauri starts
ui/src/components/MoonlightBadge.svelte
ui/src/components/RemoteLaunch.svelte    the connecting card
ui/src/views/RemotePlay.svelte           Settings › Remote play (host and client sides)
ui/src/lib/remote.ts (+ test)
ui/src/lib/i18n/en.json, fr.json
docs/manual-tests/remote-r1.md … remote-r4.md
```

---

## R1: the host

### Task 1: Protocol types and pairing

**Files:**
- Create: `crates/gu-link/Cargo.toml`, `src/lib.rs`, `src/pairing.rs`

- [x] **Step 1: Write the failing tests** in `pairing.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_code_gives_a_token_once() {
        let mut p = Pairing::default();
        let code = p.start("Mac de Wabfall", 1000, &mut fixed_rng(7));
        assert_eq!(code.len(), 6);
        let token = p.finish(&code, 1010).unwrap();
        assert_eq!(token.len(), 64);
        assert!(p.finish(&code, 1011).is_err(), "a code works once");
        assert_eq!(p.devices()[0].name, "Mac de Wabfall");
        assert!(p.check(&token).is_some());
    }

    #[test]
    fn codes_expire_and_attempts_are_limited() {
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(1));
        assert!(p.finish(&code, 121).is_err(), "expired after 2 minutes");
        let code = p.start("x", 200, &mut fixed_rng(2));
        for _ in 0..5 {
            assert!(p.finish("000000", 201).is_err());
        }
        assert!(p.finish(&code, 202).is_err(), "locked after 5 wrong attempts");
    }

    #[test]
    fn revoking_a_device_invalidates_its_token() {
        let mut p = Pairing::default();
        let code = p.start("x", 0, &mut fixed_rng(3));
        let token = p.finish(&code, 1).unwrap();
        let id = p.devices()[0].id.clone();
        p.revoke(&id);
        assert!(p.check(&token).is_none());
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-link`. Expected: FAIL.
- [x] **Step 3: Implement.** `Pairing { pending: Option<Pending { code, name, started, attempts }>, devices: Vec<Device { id, name, token_hash, paired_at, last_seen }> }`; tokens are 32 random bytes in hex, only their SHA-256 is stored; `check(token) -> Option<&Device>` compares hashes in constant time; `start` uses an injected RNG (`rand::RngCore`) so tests are deterministic (`fixed_rng(seed)` = `StdRng::seed_from_u64`). Persisted by the host in `config_dir/remote/devices.json`. Protocol types in `lib.rs` (`#[derive(Serialize, Deserialize, TS)]`):

```rust
pub struct Info { pub id: String, pub name: String, pub version: String, pub platform: String, pub macs: Vec<String>, pub moonlight_app: String }
pub struct LibraryItem { pub id: String, pub system: String, pub name: String, pub key: Option<String>, pub images: Vec<(String, String)>, pub playtime_s: u64, pub last_played: Option<i64>, pub players_max: Option<u8>, pub genre: Option<String>, pub year: Option<i32>, pub description: Option<String> }
pub struct PlayRequest { pub game: String, pub client_id: String }
pub struct Status { pub running: Option<String>, pub session_started: Option<i64>, pub last_session: Option<(String, u64)> }
```

`LibraryItem.id` is the host's game id (stable: the library row id), `key` the store key for PC games (used by the client to merge with a local copy), `images` are `(kind, url path on the host)`.
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit** `feat(link): protocol types and pairing with codes`.

### Task 2: Certificate, mDNS and the server

**Files:**
- Create: `crates/gu-link/src/cert.rs`, `mdns.rs`, `server.rs`

- [x] **Step 1: Write the failing tests**:
  - `cert.rs`: `ensure(dir)` creates `cert.pem`/`key.pem` once (10 years, CN `GameUnite <host name>`) and returns the same fingerprint on the second call; `fingerprint(pem)` is the SHA-256 of the DER in hex.
  - `server.rs` (tokio test, server on `127.0.0.1:0` with a fake `HostApi` trait: `info()`, `library()`, `image(game, kind) -> Option<PathBuf>`, `play(req) -> Result<()>`, `quit()`, `status()`): `GET /v1/info` works without a token; `GET /v1/library` without a token is 401, with a paired token 200 with the fake's items; `POST /v1/pair/start {"name"}` returns 202 and calls `HostApi::show_code(code)`; `POST /v1/pair/finish {"code"}` returns the token; `GET /v1/image/<game>/<kind>` serves only paths returned by the fake (never a path from the request); `POST /v1/play` calls the fake and returns 202.
  - `mdns.rs`: `announce` and `browse` on the same machine find each other within 3 s (ignored test on CI runners without multicast: `#[ignore]`, run by hand).
- [x] **Step 2: Run them to verify they fail.** Expected: FAIL.
- [x] **Step 3: Implement** with `rcgen`, `mdns-sd` (service `_gameunite._tcp.local.`, TXT `id`, `name`, `version`, `fp` = certificate fingerprint), `axum` + `axum-server` with `rustls` on a fixed default port (`47998`, setting; check it does not clash with Moonlight/Sunshine's ports 47984–48010: if it does, pick `47800`). Request bodies limited to 64 KiB; image route resolves the game and kind through `HostApi` only.
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit** `feat(link): HTTPS server with pairing, library, images, play and status; mDNS`.

### Task 3: What the host shares and how it plays

**Files:**
- Create: `crates/gu-app/src/remote_host.rs`
- Modify: `crates/gu-app/src/settings.rs` (`RemoteSettings { host_enabled: false, host_name: None, port: 47998, shared_systems: ["pcgames","ps3","switch","wiiu","xbox360"], clients_paired: … }`), `src-tauri/src/remote.rs`, `src-tauri/src/state.rs`

- [x] **Step 1: Write the failing tests**: `shared_items(lib, settings)` returns installed PC games and the games of shared systems that have an emulator (not hidden, not missing), with their images as `(kind, "/v1/image/<id>/<kind>")`; a pending play request (`PendingPlay { game, at }`) is consumed by `take_pending(now)` only within 60 s; `play(game)` refuses when a game is already running (409 with its name).
- [x] **Step 2: Implement** `HostApi` for the app: `play` stores the pending request and returns at once (the actual launch happens when the stream session starts, Task 4), `quit` ends the running game through the existing stop path (same as the exit combo), `status` from the running session, `show_code` emits an event the UI shows as a full-screen card on the host ("Pairing code for <client>: 482 913"; also a Windows notification when the window is hidden). `remote.rs` starts or stops the server when `host_enabled` changes; Settings › Remote play (host side): toggle, the PC's name, shared systems, paired devices with "Remove".
- [x] **Step 3: Commit** `feat(remote): the host shares its library and accepts play requests`.

### Task 4: `--stream-session` and the Apollo / Sunshine app

**Files:**
- Create: `crates/gu-app/src/apollo.rs`
- Modify: `src-tauri/src/main.rs`, `src-tauri/src/remote.rs`

The process Apollo starts must live exactly as long as the game. GameUnite is usually already running on the host (single instance), so `--stream-session` does not start a second interface: it is handled in `main` before Tauri, as a small client of a **local** endpoint of the running GameUnite (`127.0.0.1`, random port written in `config_dir/remote/local.json` with a random secret).

- [x] **Step 1: Write the failing tests**:
  - `apollo.rs`: `ensure_app(apps_json_text, exe) -> Option<String>` adds `{"name":"GameUnite","cmd":"\"<exe>\" --stream-session","auto-detach":"false","wait-all":"true","exit-timeout":"5","image-path":"<icon>"}` to `apps` when missing, updates `cmd` when the exe moved, returns `None` when nothing changes; keeps every other app and key untouched (round-trip test on a real `apps.json` copied from Wabfall's Apollo, anonymised).
  - local session endpoint (tokio test): `POST /local/session` with the secret: with a pending request, it starts the game (fake play flow) and the response stream stays open until the fake game ends, then returns `{"played_s": N}`; without a pending request it answers `{"ui": true}` at once.
- [x] **Step 2: Implement.**
  - `apollo.rs`: config file candidates `C:\Program Files\Apollo\config\apps.json`, `C:\Program Files\Sunshine\config\apps.json` (and `sunshine.conf`'s `file_apps` if set); writing needs administrator rights: GameUnite writes a temp file and runs an elevated copy (`ShellExecuteW` with `runas` on `cmd /c copy`), then restarts the service (`ApolloService` / `SunshineService`) in the same elevated command; the user sees one UAC prompt, done once from Settings › Remote play › "Add GameUnite to Apollo".
  - `main.rs`: if the first argument is `--stream-session`, read `local.json`; if GameUnite is not running, start it (`gameunite --hidden`) and wait up to 15 s for `local.json`; call `/local/session`; exit when it returns. With `{"ui": true}`: ask the running GameUnite to show its window full screen and wait until the user quits it or 6 hours pass (so browsing the host from any Moonlight client works).
  - The running GameUnite, on `/local/session` with a pending request: hides its window (no flash of the interface in the stream: the stream shows the desktop's black background until the game window appears; set the window to a black full-screen "Starting <game>…" card instead if the desktop shows), starts the game with the existing play flow, waits for its end, records the session as usual.
- [x] **Step 3: Check by hand** on the PC with Moonlight on the S24 or the Mac: pick the "GameUnite" app in Moonlight directly → the GameUnite interface shows in the stream; with a pending request made with `curl` → the game starts directly and the stream ends with the game.
- [x] **Step 4: Commit** `feat(remote): stream session process and the GameUnite app in Apollo/Sunshine`.

### Task 5: Wake-on-LAN data and the host checklist

- [x] **Step 1: Failing test** in `gu-link/src/wake.rs`: `magic_packet("A8:A1:59:15:9F:2D")` is 102 bytes (6×`FF` then 16× the MAC); bad MAC → error.
- [x] **Step 2: Implement** the packet and `send(mac, targets)` (UDP 9 to the broadcast address and to the host's last known IP). `Info.macs`: the host's physical interfaces with a MAC (`mac_address`/`sysinfo` networks), so the client can wake it later. Settings › Remote play (host) shows a checklist: Apollo or Sunshine installed and running, GameUnite app present, Wake-on-LAN reminder (BIOS and network adapter settings cannot be checked from software: a link to explanations).
- [x] **Step 3: Manual test** `docs/manual-tests/remote-r1.md` (pair a test client with `curl` or the CLI of Task 6, list, play through Moonlight on any client, quit, revoke) and PR "feat: GameUnite as a remote play host (R1)".

---

## R2: desktop clients (Windows, macOS, Linux)

### Task 6: Client, pairing screen and paired hosts

**Files:**
- Create: `crates/gu-link/src/client.rs`, `crates/gu-app/src/remote_client.rs`, `ui/src/views/RemotePlay.svelte` (client side), `ui/src/lib/remote.ts` (+ test)
- Modify: `crates/gu-app/src/cli.rs` (`--remote-hosts`, `--remote-pair <host>`, `--remote-library <host>` for tests and support)

- [x] **Step 1: Failing tests**: `LinkClient::new(addr, pinned_fp, token)` refuses a server whose certificate fingerprint differs (test with two certificates from `cert.rs` and the Task 2 server); pairing flow against the test server stores `{ id, name, addr, fp, token, macs }` in `config_dir/remote/hosts.json`, token through `Secrets` (Credential Manager / Keychain / Secret Service), never in the JSON; the UI helper lists hosts found by mDNS minus paired ones, and paired ones with "online / asleep" from a 2-second `/v1/info` probe.
- [x] **Step 2: Implement**; Settings › Remote play (client side): "PCs on this network" (mDNS), A on one → "Enter the code shown on <host>" (on-screen keyboard, digits), paired list with "Forget"; a host can also be added by address for networks without multicast (VPN).
- [x] **Step 3: Commit** `feat(remote): pair with a host from the client`.

### Task 7: Host games in the client library

**Files:**
- Create: `crates/gu-library/migrations/00NN_remote.sql`
- Modify: `crates/gu-library/src/import.rs`, `query.rs` (`GameSummary.remote_host: Option<String>`, `GameDetail.remote: Option<RemoteRef>`), `crates/gu-app/src/remote_client.rs`, `crates/gu-app/src/pipeline.rs`

```sql
ALTER TABLE games ADD COLUMN remote_host TEXT;     -- paired host id for a remote game
ALTER TABLE games ADD COLUMN remote_game TEXT;     -- the host's game id
ALTER TABLE games ADD COLUMN remote_alt_host TEXT; -- a local game also playable on this host
ALTER TABLE games ADD COLUMN remote_alt_game TEXT;
```

- [x] **Step 1: Failing tests**: syncing a host library (fake client) imports each item as a game of its system with `path = "remote/<host id>/<game id>"`, `source = "remote"`, `remote_host`/`remote_game` set, images downloaded into the client's media folder; a local game with the same store key (PC) or the same system and folded name (consoles) is not duplicated: the local row gets `remote_alt_*` instead; a host game removed from the host's list becomes missing like a deleted ROM; a remote game's play data is the host's (`playtime_s`, `last_played` written on each sync, not summed).
- [x] **Step 2: Implement** the sync as part of the import when at least one host is paired and reachable (2-second timeout; unreachable host: keep the rows as they are, no "missing"); images fetched in the background after the import, cached by `If-Modified-Since`.
- [x] **Step 3: Commit** `feat(remote): host games in the client library, merged with local copies`.

### Task 8: Finding and starting Moonlight

**Files:**
- Create: `crates/gu-app/src/moonlight.rs`

- [x] **Step 1: Failing tests** with a fake environment: Moonlight found at `C:\Program Files\Moonlight Game Streaming\Moonlight.exe` (Windows), `/Applications/Moonlight.app/Contents/MacOS/Moonlight` or `~/Applications/…` (macOS), `PATH` `moonlight`, Flatpak `com.moonlight_stream.Moonlight` (`flatpak run`) or AppImage in `~/Applications` (Linux); `stream_args(host, app, screen)` = `["stream", host, app]` plus `--resolution WxH --fps N` when the client did not set them in Moonlight (setting `remote.pass_resolution`, default on); missing Moonlight → `NotInstalled` with the platform's official source (GitHub releases, Flathub, Homebrew `moonlight` cask).
- [x] **Step 2: Implement.** Check the CLI against the installed Moonlight's `--help` (Moonlight-qt: `Moonlight stream <host> <app>` with `--resolution`, `--fps`, `--bitrate`…). The host name passed is the one Moonlight knows: store the host's address and name at pairing; try the address first.
- [x] **Step 3: Commit** `feat(remote): find and start Moonlight on Windows, macOS and Linux`.

### Task 9: The Remote launch plan

**Files:**
- Modify: `crates/gu-app/src/resolve.rs` (`Plan::Remote { host, game }`), `crates/gu-app/src/play.rs`, `src-tauri/src/session.rs`, `ui/src/components/RemoteLaunch.svelte`, `ui/src/components/MoonlightBadge.svelte`, `Poster.svelte`, `Wide.svelte`, `ui/src/views/Game.svelte`

- [x] **Step 1: Failing tests** (fakes for link client, Moonlight runner, waker, clock):
  - awake host: steps `Connecting` → `Starting` (play request accepted) → `Streaming` (Moonlight process started) in that order, under 1 s of fake time;
  - asleep host: `/v1/info` fails → `Waking` (magic packets sent) → probes every second up to 90 s → then as above; never waking → `Failed { reason: "<host> did not wake up", fix: "Check Wake-on-LAN…" }`;
  - Moonlight exits → `Ended`: `/v1/status` gives the session's played seconds, written to the client's session for this game; Moonlight exits within 5 s of starting and the host reports no running game → `Failed` with "Moonlight could not connect: pair this device in Moonlight first";
  - a game with both a local and a host copy: `prepare` with `where = Local` gives the normal plan, `where = Remote` the remote one; default from the setting `remote.prefer` (`local`).
- [x] **Step 2: Implement** the plan in `play.rs` as a state machine driven by the existing session thread; events `remote-launch-step` feed `RemoteLaunch.svelte` (the connecting card of the mockup: game art, three steps with check marks and a spinner, B cancels before streaming starts). The exit combo on the client is not needed: the host's GameUnite sees the stream's virtual pad and ends the game itself (combo setting of the host); document it in the manual test.
- [x] **Step 3: UI**: `MoonlightBadge.svelte` (round dark pill with the stream icon, `aria-label` "Via Moonlight"), on tiles of remote games and of local games with a remote alternative (smaller); the game page shows "Plays on <host> through Moonlight" and, for a game with both, "Play here" (A) and "Play on <host>" (X); a home row "On <host>" (recently played remote games) added to the default home layout when a host is paired.
- [x] **Step 4: Run** all tests; **commit** `feat(remote): one-press remote play with wake, launch, stream and session card`.

### Task 10: Manual test from the Mac and PR

- [x] `docs/manual-tests/remote-r2.md`: pair the Mac with the PC; PC game and PS3 game from the Mac: time from A to the game on screen (target: under 3 s when the PC is awake); PC asleep: woken and played; quit in game → back on the Mac with the session card and play time; Moonlight not paired → clear card; the same from a second Windows PC and from Linux (Steam Deck Desktop Mode) when available.
- [x] Full check; PR "feat: remote play from desktop clients (R2)".

---

## R3: Android client

### Task 11: Moonlight's intent

- [x] **Step 1: Research (time-boxed, one hour)**: in Moonlight Android's source (`moonlight-android`, `ShortcutTrampoline` / `AppView` activities), the intent that starts a stream of a given app on a given host (extras such as host UUID or name and app id or name); write the findings at the top of `crates/gu-app/src/moonlight.rs`'s Android section.
- [x] **Step 2: Failing test**: `android_intent(host, app)` gives the `IntentSpec` of A1 (package `com.limelight`, activity, extras) from the findings.
- [x] **Step 3: Implement** through A1's `launchIntent`; the Remote plan's `Streaming` step ends at the next `app-resumed` (A1.2) instead of a process exit; Moonlight missing → Play Store / GitHub (Obtainium) offer.
- [x] **Step 4:** Remove section 7.4 of the cross-platform spec in favour of this one (edit the spec, one paragraph pointing here) and close A1.4 in the Android plan.
- [x] **Step 5: Manual test** `remote-r3.md` from the handheld and the S24; PR "feat: remote play from Android (R3)".

---

## R4: installs on the host from a client

### Task 12: Remote downloads

- [x] **Step 1: Failing tests**: host routes `GET /v1/downloads` (the D1 `Queue` without file paths) and `POST /v1/install {"game"}` (owned, not installed games of the host: the host's PC library gets owned games in `LibraryItem` with `installed: false`); the client shows host downloads in its Downloads screen under a "On <host>" heading, polling every 2 s while the screen is open, and the remote tile shows the ring; `Install on <host>` on an owned game of the host.
- [x] **Step 2: Implement.** Steam's install dialog appears on the host's screen: the client says "Confirm on <host> (Steam's window)"; with the host's GameUnite in front and Steam in Big Picture, the user can confirm it from the stream (start a "GameUnite" session from the client) — document it rather than try to bypass it. Epic and GOG (D2) need no confirmation.
- [x] **Step 3: Manual test** `remote-r4.md` (start an Epic install on the PC from the Mac, follow it, play it remotely when done); PR "feat: install games on the host from a client (R4)".

---

## Self-review against the spec (section 3)

| Spec | Where |
|---|---|
| 3.1 host and clients, Moonlight paired once | R1, R2 (Moonlight's own pairing checked by the failure card) |
| 3.2 link: off by default, mDNS, HTTPS, code pairing, library with images, play, quit, status, install, wake | Tasks 1, 2, 3, 5, 12 |
| 3.3 Apollo/Sunshine "GameUnite" app, `--stream-session` living as long as the game, interface when no request | Task 4 |
| 3.4 badge, merged copies with Play here / Play on host, home row, Play sequence, session card, quit, Moonlight missing | Tasks 7, 8, 9 |
| 3.5 resolution and fps passed, host prepares first, previews stopped, clear errors | Tasks 8, 9 |
| Android | R3 |
