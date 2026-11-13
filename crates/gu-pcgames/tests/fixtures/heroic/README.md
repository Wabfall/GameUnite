# Heroic fixtures

Anonymised examples built from the public formats Heroic uses:

- `legendary-installed.json`: `legendaryConfig/legendary/installed.json`, a map keyed by Epic
  app name.
- `gog-installed.json`: `gog_store/installed.json`, `{ "installed": [...] }` with the
  `appName` field.
- `gog-library.json`: `store_cache/gog_library.json` (older `gog_store/library.json`), the
  owned GOG list with `{ "games": [...] }`.

Install paths point at `/home/deck` and no account name, token or personal path is kept.
**Not captured** from a real Heroic install yet: the field names were taken from Heroic's
source and from the public examples; L1's manual test on a Linux desktop with Heroic checks
a real file.
