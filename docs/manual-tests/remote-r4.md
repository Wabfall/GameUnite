# Manual checks — remote installs R4 (downloads on the host from a client)

Automated coverage: `cargo test -p gu-link` (authenticated `GET /v1/downloads` and
`POST /v1/install`, the client's pinned TLS calls), `cargo test -p gu-app` (owned PC games shared
with `installed: false`, host queue and install through the fake TLS host), `cargo test -p
gu-library` (a remote row keeps the host's `installed` state, a later sync turns it on),
`cargo test -p gameunite`. The steps below need the real PC, a paired client and a store account:
the agent could not run them.

1. [ ] **Owned games reach the client** — on the host, open GameUnite › Settings › Store games and
   show owned games (`show_owned`). On the paired client, the host's owned but not installed PC
   games appear in the library with the Moonlight badge; their page shows "Install on <host>"
   instead of "Play on <host>". *(for Wabfall)*
2. [ ] **Epic install from the client** — on the client, open an owned Epic game of the host and
   press "Install on <host>". The client says "Install started on <host>"; the host's Legendary
   starts the download. In the client's Downloads screen, under "On <host>", the game shows its
   ring, size, speed and time left, refreshed every 2 s. *(for Wabfall, needs the Epic account of
   D2)*
3. [ ] **Steam confirmation stays on the host** — start a Steam install the same way. Steam's
   install dialog opens on the host's screen; the client's line says "Confirm on <host> (Steam's
   window)". Confirm it on the host (or from a "GameUnite" stream session, see
   `remote-r1.md`), then the progress follows on the client. *(for Wabfall)*
4. [ ] **Tile ring** — while a host install runs, its tile in the client's library shows the same
   ring and state as the Downloads screen, and the local downloads keep theirs. *(for Wabfall)*
5. [ ] **Play when done** — when the install finishes on the host, the client's library refreshes
   by itself: the game page now offers "Play on <host>" and the remote launch works (R2 steps 3
   and 6). *(for Wabfall)*
6. [ ] **Host asleep or off** — put the host to sleep and open Downloads on the client: the host
   section disappears (the poll is silent, no error toast). Start a remote install while the host
   is asleep: the client shows the host's error, nothing is queued locally. *(for Wabfall)*
7. [ ] **Not shared** — turn "PC games" off in the host's Remote play settings: its downloads no
   longer appear under "On <host>" and the client cannot start one (400 "this game is not
   shared"). *(for Wabfall)*

Known limits of this PR:

- Only D1/D2 stores are covered: a Steam install still needs its confirmation on the host; the
  protocol never exposes file paths or store tokens.
- The host queue is polled every 2 s while the Downloads screen is open and every 5 s elsewhere;
  every poll opens a TLS client per paired host.
- The client cannot pause, reorder or cancel a host install (the protocol has no such routes in
  R4); it only shows the queue and starts an install.
