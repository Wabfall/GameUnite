# Manual test: library roots and ROM recognition (standalone S1)

What the automated tests cover: folder aliases, unique extensions, header sniffing, roots to
system folders, import and launch from a second root, folder watching, Organise plan/apply/undo.

What needs a real library (for Wabfall):

1. [ ] ES-DE layout (`roms/snes`, `roms/ps2`…): Settings › Library › Game folders shows the main
   folder, the same games and play data as before S1.
2. [ ] No-Intro names (`Nintendo - Game Boy Advance/`), French names (`Super Nintendo`), EmuDeck
   layout: every console is recognised in Settings › Library › Game folders.
3. [ ] A messy folder with mixed `.nds`, `.gba`, PS2 `.iso`, GameCube `.iso`, PS1 `.chd`, `.txt`
   and `.jpg`: at least 95 % recognised without checksums; the rest is in Library › Not recognised,
   and one fix (console choice) puts them in the library.
4. [ ] Second root on an external disk, unplugged: its games become missing; plugging it back makes
   them come back (Rescan now).
5. [ ] NAS share root: no watcher (the line says "Network: rescanned every N min"), rescan works on
   demand; a change appears after N minutes or Rescan now.
6. [ ] Organise on a copy of the messy folder: the plan lists moves, conflicts and unknown folders;
   "Do it" moves files, "Undo" puts everything back and removes the created folders.

Checks the agent ran: `cargo test --workspace`, `npm --prefix ui run test`,
`npm --prefix ui run check`, and the ignored `scan_3000_files_under_10_s` (time in the PR).
