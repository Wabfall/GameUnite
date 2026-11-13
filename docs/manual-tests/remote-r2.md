# Manual checks — remote play R2 (desktop clients)

Automated coverage: `cargo test -p gu-link` (pinned certificate, pairing against the test server),
`cargo test -p gu-app` (pairing storage, hosts online/asleep, host library sync, Moonlight
detection, Remote launch state machine, local/remote `prepare`), `cargo test -p gu-library`
(remote rows, merging with local copies, missing games, host play time), `cargo test -p gameunite`
(bindings and state). The steps below need two real machines and a real Moonlight install: the
agent could not run them.

Windows is the client verified here. The macOS client needs M1 and the Linux client needs L1
(both are not merged yet); their code paths exist and are unit-tested with fake environments.

1. [ ] **Pair from a second Windows PC** — Settings › Remote play › "PCs on this network" lists the
   host once it shares its library. Pick it, type the six digits shown on the host. The PC moves to
   "My PCs", online. Restart GameUnite: it is still paired and online. *(for Wabfall)*
2. [ ] **Host games appear** — after pairing, the host's installed PC games and its shared console
   games are in the library with the Moonlight badge. A PC game that also exists on the client is
   not duplicated: its page offers "Play here" and "Play on <host>". *(for Wabfall)*
3. [ ] **Awake host, PC game** — press "Play on <host>": the connecting card shows Connecting,
   Starting, Streaming, then the game appears in the stream. Time from the press to the game on
   screen: under 3 s on the LAN. *(for Wabfall)*
4. [ ] **Awake host, PS3 game** — same with a shared console game; the host's emulator opens and
   the stream shows it. *(for Wabfall)*
5. [ ] **Sleeping host** — put the PC to sleep (not shut down). Press "Play on <host>": the card shows
   Waking, the PC wakes, the game starts. Wake-on-LAN is already configured on the PC. *(for Wabfall)*
6. [ ] **Quit in game** — use the host's exit combo (Select + Start twice by default) on the client's
   pad. The game closes on the host, Moonlight closes, the client shows the session card with the
   host's played time. The exit combo of the client is not used for remote games. *(for Wabfall)*
7. [ ] **Moonlight not paired** — remove the host from Moonlight's own paired PCs, then press
   "Play on <host>": the stream closes at once and the error says "Moonlight could not connect —
   pair this device in Moonlight first." *(for Wabfall)*
8. [ ] **Forget a host** — Settings › Remote play › the paired host › Forget: its games leave the
   library and it must be paired again; its token is gone from the credential manager. *(for Wabfall)*
9. [ ] **Address instead of mDNS** — on a network where discovery is blocked (VPN), "Add a PC by
   address" with `<ip>:47800` (or just the IP) works and pins the certificate seen on the wire.
   *(for Wabfall)*
10. [ ] **From the Mac (after M1)** — pair the Mac with the PC; repeat steps 3 to 7. Time from A to
    the game on screen is the plan's target. *(for Wabfall, after M1)*
11. [ ] **From Linux (after L1)** — Steam Deck Desktop Mode: repeat step 1 and 3 (Flatpak or AppImage
    Moonlight). *(for Wabfall, after L1)*

Known limits of this PR:

- Host images are downloaded during the import, not in the background, and are fetched again on each
  sync (no `If-Modified-Since` yet).
- The default home layout gains an "On my PC" row for new `home.json` files; an existing home file
  keeps its rows (add the row from the home editor, or reset the home layout).
- The macOS and Linux Moonlight paths are detected from the documented install locations but were
  not checked on real machines.
