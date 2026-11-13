# Manual test: L2, emulators installed and configured on Linux

What L2 adds: Flathub or AppImage catalogue entries, `flatpak install --user` and AppImage
installs in `~/Applications`, Flatpak data roots, system SDL 3, Vulkan/DRM GPU detection and
the Steam Deck 1280x800 preset.

Use a scratch library so the real setup is not touched:

```bash
GAMEUNITE_DATA_DIR="$HOME/GameUnite-l2-test" ./gameunite
```

The agent ran the Windows tests and the new unit tests (fake Flatpak runner, fake HTTP,
Vulkan summary fixture). Everything below is **for Wabfall** on a Linux desktop (Fedora or
Ubuntu VM is fine) with Flatpak from Flathub.

## 1. Installing from the catalogue

- [ ] Settings › Emulators shows the Linux offer for RetroArch, PCSX2, Dolphin, PPSSPP,
      melonDS, Azahar, Cemu, RPCS3, xemu, Flycast and DuckStation.
- [ ] Installing PCSX2, Dolphin and RetroArch uses `flatpak remote-add --user` then
      `flatpak install --user --noninteractive flathub <id>`; nothing asks for a password.
- [ ] The progress bar moves while `flatpak install` prints percentages.
- [ ] The emulators appear in the list after the install and their Flatpak exports launch.
- [ ] Uninstalling one removes only what GameUnite installed; its settings and saves stay.
- [ ] On a machine without Flatpak, the error says to install Flatpak from the distribution
      (no `sudo`, no `--system` was run).
- [ ] An AppImage entry (when present in the catalogue) is downloaded, its SHA-256 checked,
      put in `~/Applications` and made executable.

## 2. Data roots, pads and quality

- [ ] PCSX2 installed as a Flatpak reads and writes
      `~/.var/app/net.pcsx2.PCSX2/config/PCSX2`; RetroArch
      `~/.var/app/org.libretro.RetroArch/config/retroarch`.
- [ ] A native or AppImage emulator reads/writes `~/.config/<emulator>`.
- [ ] Pads work in RetroArch, PCSX2 and Dolphin; player 1 is the pad the user expects.
- [ ] Quality settings follow the GPU: `vulkaninfo --summary` or
      `/sys/class/drm/card*/device/{vendor,device}` is read; an unknown GPU keeps Medium.
- [ ] On a Steam Deck (Desktop Mode) the target is 1280×800 and docked output follows an
      external monitor.

## 3. RetroAchievements

- [ ] GameUnite builds with gcc on Linux (the Ubuntu CI job runs `cargo test --workspace`
      with `gu-cheevos`); an achievement set loads for a game with a known hash.

## 4. Windows unchanged

- [ ] Windows catalogue entries still install as before.
