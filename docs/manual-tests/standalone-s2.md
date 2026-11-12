# Manual checks: emulators already on the machine (S2)

Automated checks already run (tests below): every source lists the executables `gu-emu`
recognises, the same executable is kept once, the recommendation follows the user's choice,
then the saves, then GameUnite's install, then the newest version, the cache round-trips,
the chosen executables go in front of the find rules, and a system's default command is the
first emulator present.

- [x] **Dev PC (agent)**: `cargo test -p gu-emu discover::real::tests::real_machine -- --ignored`
      lists the Scoop installs (RetroArch, PCSX2 2.8.2, Dolphin, DuckStation, PPSSPP, Cemu,
      RPCS3, Vita3K, xemu, melonDS, azahar, Eden, shadPS4, Xenia) with their source, version
      and portable layout, plus two Cemu installs (Scoop 2.6 and `…\Games\cemu-2.0-65`,
      version 2.0.65). The whole run takes 0.24 s. (The Start menu shortcuts of that profile
      point back at the machine through its network name and are skipped; the local paths are
      found by Scoop.)
- [ ] **1. Every source.** On a PC with a portable RetroArch in `D:\Emulation`, PCSX2 from
      Scoop, Dolphin from its installer, and RetroArch from Steam: Settings › Emulators shows
      all of them with the right source and version, and a game launches with them without
      installing anything. *(for Wabfall)*
- [ ] **2. Two installs, saves only in the old one.** Two PCSX2 (`C:\Emulators`, old, and
      Scoop, new), saves only in the old one: the old one is recommended; choosing the new one
      in the choice dialog survives a restart. *(for Wabfall)*
- [ ] **3. Other frontends.** A RetroBat or LaunchBox install: its emulators are found (folder
      source). *(for Wabfall)*
- [ ] **4. Nothing installed.** On a clean Windows account: nothing is found, and the install
      offers of E1 are unchanged. *(for Wabfall)*
- [ ] **5. Search again and extra folder.** "Search again" shows a spinner then the same rows;
      "Add a folder to search" with a folder holding an emulator finds it. *(for Wabfall)*
