# Steam shortcuts fixture

`shortcuts.vdf` follows the binary KeyValues format Steam writes: root `shortcuts`, one
numbered object per non-Steam game, `0x00`/`0x01`/`0x02` values and `0x08` object ends.
The two entries are anonymised (`/home/deck`, no account id, no token).

**Not captured** from a real Steam: the file was built from the documented format (Valve's
binary KeyValues, Steam ROM Manager and RPCS3's writer) so the round-trip test fixes the
byte order and field set. L3's manual test on the Deck checks a file Steam itself wrote.
