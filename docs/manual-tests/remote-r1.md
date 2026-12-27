# Manual checks — remote play R1 (the host)

Automated coverage: `cargo test -p gu-link` (pairing, certificate, HTTPS routes, local session,
Wake-on-LAN packet), `cargo test -p gu-app` (`shared_items`, pending plays, Apollo `apps.json`),
`cargo test -p gameunite` (state, events). The steps below need the real PC, its Apollo service,
a real game and a second device with Moonlight: the agent could not run them.

Port: `47800` by default. Sunshine/Apollo own `47984-48010`, so `47998` (the value first written
in the plan) is **not** free; the plan says to pick `47800` in that case.

1. [ ] **Start the host** — Settings › Remote play: turn on "Let other devices play my games".
   The section shows the certificate fingerprint and no error; the log says
   `remote host listening on 0.0.0.0:47800`. *(for Wabfall)*
2. [ ] **Pair with a test client** — the code is never sent, so a plain HTTP request cannot pair:
   use GameUnite's own console, from another device or in PowerShell on the same PC, with a data
   folder of its own:
   ```powershell
   $env:GAMEUNITE_DATA_DIR = "$env:TEMP\gu-test-client"
   gameunite --remote-pair 127.0.0.1:47800
   ```
   The host shows the full-screen card "Pairing code for …: 123 456" (and a Windows notification
   when the window is hidden). Type the code in the console: it answers `paired with …`, and the
   client appears under "Paired devices". Its token, which the next steps need, is in the
   credential store under `remote-<id>` (`remote/hosts.json` has the id). *(for Wabfall)*
3. [ ] **Library** — with `Authorization: Bearer <token>`, `GET /v1/library` lists the installed
   PC games and the games of the shared consoles that have an emulator; an image URL from the
   answer downloads. Without the token it answers 401. *(for Wabfall)*
4. [ ] **Apollo app** — Settings › Remote play › "Add GameUnite to Apollo": Windows asks for
   administrator rights once, then the section says "App present". `apps.json` keeps every other
   application and gains `GameUnite` with `"<gameunite exe>" --stream-session`. *(for Wabfall)*
5. [ ] **Browse the host from Moonlight** — open Moonlight on the S24 or the Mac, choose the
   "GameUnite" app: the GameUnite interface appears in the stream, in full screen. *(for Wabfall)*
6. [ ] **Play a game through the stream** — pair a client as in step 2, then:
   ```powershell
   Invoke-RestMethod -SkipCertificateCheck -Method Post `
     -Uri https://127.0.0.1:47800/v1/play `
     -Headers @{ Authorization = "Bearer <token>" } `
     -ContentType application/json -Body '{"game":"<host game id>"}'
   ```
   Open the "GameUnite" app in Moonlight within a minute: the host hides its window, starts the
   game, and the stream ends by itself when the game quits. `GET /v1/status` then reports the
   session in `lastSession`. *(for Wabfall)*
7. [ ] **Quit** — start a game as in step 6 and call `POST /v1/quit` with the token: the game
   stops like the exit combo, without closing GameUnite. *(for Wabfall)*
8. [ ] **Revoke** — Settings › Remote play: remove the test client. Its old token now gets 401
   from `/v1/library`; it must pair again. *(for Wabfall)*
9. [ ] **Wake-on-LAN data** — `GET /v1/info` lists the PC's MAC addresses. Put the PC to sleep
   (not shut down) and wake it with a magic packet to UDP 9 (R2's client does this); Wake-on-LAN
   is already enabled in the BIOS and adapter settings. *(for Wabfall)*
10. [ ] **Off** — turn the host toggle off: port 47800 stops listening and the mDNS service
    disappears; no error is logged. *(for Wabfall)*
