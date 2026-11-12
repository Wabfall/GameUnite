# Manual checks — standalone S4 (store accounts and owned games)

Automated coverage: `cargo test --workspace` (parsers and cache), `npm --prefix ui test` (chips,
Install action, Stores section) and `npm run e2e -- stores` (uninstalled tile, badge, sheet
button, Installed chip, Stores section). The steps below need real stores, a real key or real
games; the agent could not run them.

1. [ ] **Steam account** — Settings › Stores › Steam account, paste a Web API key from
   `steamcommunity.com/dev/apikey` (profile's game details public). The toast shows the owned
   count; the section then shows the SteamID64 and the update date. Compare with the Steam
   client's library, minus tools (runtimes, Proton, Steamworks). *(for Wabfall)*
2. [ ] An owned game that is not installed is greyed, carries "Not installed", and its sheet's
   main button reads "Install on Steam"; pressing it opens Steam's install dialog on that game.
   After installing it from Steam, the next import shows it installed with its Steam play time
   kept as a seed. *(for Wabfall)*
3. [ ] **Wrong key** — connect with a bogus key: an error message appears and the key is not
   kept (the section still shows "Connect Steam"). **Private profile** — the message points to
   the profile privacy setting. *(for Wabfall)*
4. [ ] **Disconnect** — owned-only games disappear after the next import (they become missing,
   then purged after `purgeMissingAfterDays`); installed games stay. *(for Wabfall)*
5. [ ] **Offline start** — with a cached list, start the PC offline: the import uses the cache
   and shows no error. *(for Wabfall)*
6. [ ] **GOG with Galaxy** — owned games are listed; an installed GOG game launches without
   Galaxy running (through its executable). *(for Wabfall)*
7. [ ] **Epic with Heroic logged in** — owned games are listed; "Install" opens the Epic
   launcher on the game. *(for Wabfall)*
8. [ ] **EA app, Battle.net, Xbox app** — one installed game of each is listed and launches
   (note any store you could not test; the agent had none of these installed). *(for Wabfall)*
9. [ ] **Every store off** — with all seven store toggles off, the import reads nothing (check
   the log). *(for Wabfall)*
10. [ ] **Xbox games folder renamed** — a custom folder name (`.GamingRoot`) is not found: only
    the default `<drive>:\XboxGames` is scanned. Known limit. *(for Wabfall)*
