# Manual checks: launching, storage and PC games (A1)

Automated checks already run: `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo test --workspace` (with `-j 1`: parallel rustc invocations
crashed with `STATUS_STACK_BUFFER_OVERRUN` on this machine), `cargo check --target
aarch64-linux-android --workspace`, `npm --prefix ui run check`, `npm --prefix ui test` and
`:gu-android:testDebugUnitTest`. The Rust tests cover ES-DE's Android commands, the intent
session's quick exit and usage stats, the SAF scanner, the Moonlight Android intent payload
(`com.limelight/.ShortcutTrampoline`, `UUID`/`Name`/`AppName`) and a stream that ends on the next
`app-resumed`. None of them touches a device, a PC or the network.

- [x] **Automated**: the checks above pass.
- [ ] **One game per installed emulator**: RetroArch, Dolphin, AetherSX2/NetherSX2-class PS2,
      PPSSPP, DuckStation (whichever are installed): pick a ROM folder through the system picker,
      scan, start one game on each; the emulator opens on the game, Back returns to GameUnite and
      play time is counted. *(for Wabfall: needs the handheld and the emulators)*
- [ ] **Play time**: play a game for at least a minute, quit, and check the game page shows that
      time; with usage access granted the duration matches the emulator's foreground time, without
      it the interval between leaving and coming back. *(for Wabfall)*
- [ ] **SD-card folder**: put ROMs on a real SD card, grant that folder with the system picker,
      scan and start a game from it. *(for Wabfall: needs the handheld and a real SD card)*
- [ ] **NAS share through a SAF provider**: install a document provider that exposes a network
      share (for example a Samba/WebDAV provider), pick a folder through it, scan and launch one
      game; emulators that only take a file path are flagged "needs a file path". *(for Wabfall:
      if a provider is available; otherwise note "not available")*
- [ ] **PC game through Moonlight**: see the setup below. One PC game starts the stream on the PC
      with no manual step on the handheld, and quitting the stream returns to GameUnite with the
      host's play time.
- [ ] **PC game, failure case**: stop Apollo/Sunshine on the PC, press "Play on <host>": the
      connecting card explains that the streaming server did not answer, and GameUnite stays
      usable.

## PC game through Moonlight: exact setup for Wabfall

Checked against Moonlight Android **v12.2** (12 September 2026) and Sunshine
**v2026.914.233613** (15 September 2026); Apollo is a fork of Sunshine and uses the same
GameStream `/serverinfo` and shortcut contract. The Moonlight sources checked are `master`
(13 November 2026): `ShortcutTrampoline.java`, `AppView.java`, `Game.java`, `ServerHelper.java`
and `AndroidManifest.xml`.

1. On the PC: GameUnite, Settings > Remote play: enable the host and add the **GameUnite** app to
   Apollo/Sunshine ("Add GameUnite to Apollo"; one administrator prompt). Apollo/Sunshine must keep
   its default GameStream ports (`47989` HTTP, `47984` HTTPS). The PC game must be installed on the
   host and shared by its GameUnite library.
2. On the handheld: install Moonlight **v12.2** from the Play Store (or the same APK from
   `github.com/moonlight-stream/moonlight-android`). Add the PC in Moonlight with its PIN, pair it,
   and open the PC once so Moonlight caches its app list: GameUnite starts the app by name, and
   Moonlight resolves the id from that cache.
3. In GameUnite on the handheld: Settings > Remote play, pair with the PC (the 6-digit code shown on
   the TV), then open a PC game and press "Play on <host>". GameUnite asks the host to play it,
   starts Moonlight on the **GameUnite** app, and follows the stream until Android returns to
   GameUnite.

Known limit: Android does not let GameUnite close Moonlight. Cancelling from the connecting card
clears the session in GameUnite, but Moonlight (and the stream on the PC) keeps running until the
user leaves it.
