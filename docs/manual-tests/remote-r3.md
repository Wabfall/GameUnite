# Manual checks — remote play R3 (Android client)

Automated coverage: `cargo test -p gu-app` (the Moonlight Android intent, the `app-resumed` stream
end and the Play Store / GitHub offer), and the Android target check `cargo check --target
aarch64-linux-android -p gu-app`. The steps below need the handheld, the S24 and the PC: the agent
could not run them.

## Setup for Wabfall

1. On the PC: GameUnite, Settings › Remote play, enable the host, then "Add GameUnite to Apollo"
   (one administrator prompt). Apollo or Sunshine must be installed and running.
2. On the handheld: install Moonlight (Play Store, or the same APK from
   `github.com/moonlight-stream/moonlight-android`) or Artemis, add the PC in it with its PIN and
   pair it. GameUnite uses the one that is installed; with both, Artemis first, then the one a game
   has already run through.
3. Still on the handheld: in GameUnite, Settings › Remote play, pair with the PC (the 6-digit code
   shown on the TV).

## Steps

1. [ ] **Pair the handheld with the PC** — type the six digits shown on the host. The PC moves to
   "My PCs", online, and its games appear in the library with the Moonlight badge.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
2. [ ] **Awake PC, PC game** — press "Play on <host>": the game starts on the PC with no manual step
   on the device. Note the time from A to the game on screen: target under 3 s with the PC awake.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
3. [ ] **Awake PC, shared console game** — the same with a shared console game (for example PS3):
   the host's emulator opens and the stream shows it.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
4. [ ] **Sleeping PC** — put the PC to sleep (not shut down) and press "Play on <host>": the magic
   packet wakes it, then the game starts. Wake-on-LAN is already configured on the PC.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
5. [ ] **Quit in game** — quit the game on the host (its exit combo or its own menu): Moonlight
   returns and Android comes back to GameUnite with the session card and the host's play time.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
6. [ ] **Moonlight not paired** — remove the PC from Moonlight's own paired PCs, then press "Play on
   <host>": a clear error card tells you to pair it in Moonlight first.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
7. [ ] **Moonlight not installed** — uninstall Moonlight, then press "Play on <host>": GameUnite
   offers the Play Store or GitHub (Obtainium) and explains the pairing.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
8. [ ] **Apollo/Sunshine stopped** — stop Apollo or Sunshine on the PC, then press "Play on <host>":
   a clear error card says the streaming server did not answer, and GameUnite stays usable.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
9. [ ] **GameUnite closed on an awake PC** — quit GameUnite on the PC (tray icon too) and press
   "Play on <host>": the stream opens, GameUnite starts there, then the game. Quit the game:
   GameUnite is still open on the PC (task manager), and the next Play is as fast as in step 2.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
10. [ ] **A session already open** — stream "Desktop" from Moonlight, leave it without quitting,
   then press "Play on <host>": Moonlight asks once to quit it, then the game starts. The same with
   a "GameUnite" session left open: no question. With another game left running on the PC: its name
   is given and it goes on.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
11. [ ] **Another network** — play once at home, then turn the Wi-Fi off (mobile data, VPN off) and press
   "Play on <host>": within about five seconds, the card says that this device is not on the PC's
   network. Settings › Remote play says it too. Turn the VPN on and try again: the game starts.
   *(for Wabfall: needs the handheld / the S24 and the PC)*
12. [ ] **Repeat on the S24** — pair the S24 with the PC and repeat steps 2, 3, 5, 6, 9, 10 and 11.
   *(for Wabfall: needs the handheld / the S24 and the PC)*

Known limits of this PR:

- Android does not let GameUnite close Moonlight. Cancelling from the connecting card clears the
  session in GameUnite, but Moonlight and the host's stream keep running until the user leaves it.
