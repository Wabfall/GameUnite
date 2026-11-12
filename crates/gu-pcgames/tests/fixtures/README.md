# Store file fixtures

Files captured once from a real Windows PC, anonymised, so the parsers are pinned by real
formats instead of documentation alone. Each entry says where the file comes from, the capture
date and what was anonymised.

The agent that implemented S4 could not read the owner's PC (Steam, GOG Galaxy, EA app,
Battle.net, Xbox app). Every fixture below is therefore **not captured**: the formats are the
ones documented in `docs/superpowers/plans/2026-11-12-standalone-s4-stores.md` and the
community sources it cites, and the tests use inline samples. Capturing these files on a real
PC and adding them here is left to Wabfall; anything they reveal that contradicts a parser
must be fixed and noted in the PR.

| File | Source | Date | Anonymised | Status |
|---|---|---|---|---|
| `steam/loginusers.vdf` | `<Steam>\config\loginusers.vdf` | — | SteamID64 → `76561190000000001`, `76561190000000002`; account and persona names → `user1`, `user2` | not captured |
| `steam/owned.json` | `https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key=…&steamid=…&include_appinfo=1&include_played_free_games=1&format=json`, 5 games kept, one never played (`rtime_last_played` 0) | — | key removed from the URL, SteamID64 anonymised | not captured |
| `legendary/metadata/*.json` | `%APPDATA%\heroic\legendaryConfig\legendary\metadata\` (one game, one DLC, one non-game app) | — | account and folder names anonymised | not captured |
| `gog/schema.sql` | `%ProgramData%\GOG.com\Galaxy\storage\galaxy-2.0.db`, `.schema` of `ProductPurchaseDates`, `GamePieces`, `GamePieceTypes`, `InstalledBaseProducts` and 3 title rows | — | only the table schemas and 3 rows, no account data | not captured |
| `ea/installerdata.xml` | `<game>\__Installer\installerdata.xml` | — | content ids kept (public), paths anonymised | not captured |
| `xbox/MicrosoftGame.config` | `<drive>:\XboxGames\<Game>\Content\MicrosoftGame.config` | — | package name and display name of a public game kept | not captured |
| `battlenet/uninstall.txt` | `reg query HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall /s /f "Battle.net\Agent"` | — | paths anonymised | not captured |
