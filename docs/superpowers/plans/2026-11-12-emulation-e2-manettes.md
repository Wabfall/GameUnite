# Émulation E2 — manettes : implementation plan

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The pads plugged in work in every managed emulator without any setting: players 1 to 4, gyroscope, and the same shortcuts everywhere.

**Architecture:** New crate `gu-pads`: pads seen by SDL 3 (`SDL3.dll` loaded at run time with `libloading`), player order, common hotkeys, and one adapter per emulator that turns players + hotkeys into `gu-emu` intents. Adapters are pure functions tested on real configuration files (fixtures copied from Wabfall's working setup, verified by `ref-configs/pc/manette-bascule.py` and `ref-configs/pc/dolphin-manettes.py`). A `PadsSource` (`IntentSource` of E0) runs them before each launch. Spec: `docs/superpowers/specs/2026-11-12-emulation-unifiee-design.md` §6.

**Tech Stack:** Rust, `libloading`, SDL 3 (zlib), Svelte 5.

**Prerequisite:** E0 merged. E1 is not required. Branch `emulation-e2` from `main`.

**Conventions:** as in E0. The verified knowledge of ref-configs is the reference for every adapter: when a test expectation below and the behaviour of Wabfall's working files disagree, the working files win (fix the test and note it in the spec's decisions).

---

## File structure

```
crates/gu-emu/src/model.rs            MODIFY: Value::Many (repeated INI keys)
crates/gu-emu/src/ini.rs              MODIFY: get/set of repeated keys
crates/gu-pads/
  Cargo.toml
  src/lib.rs
  src/model.rs                        Pad, PadType, Player, Btn, Hotkeys, Layout rule
  src/sdl.rs                          SDL3.dll loader (PadSource), two passes (RawInput on/off)
  src/players.rs                      order of players, players.json
  src/adapters/mod.rs                 intents(def id, players, hotkeys, det) dispatch
  src/adapters/retroarch.rs
  src/adapters/pcsx2.rs               PCSX2 and DuckStation (same SDL-n syntax)
  src/adapters/dolphin.rs
  src/adapters/azahar.rs
  src/adapters/eden.rs
  src/adapters/ryujinx.rs
  src/adapters/cemu.rs
  src/adapters/rpcs3.rs
  src/adapters/xemu.rs
  templates/                          verified blocks copied from Wabfall's configs
  tests/fixtures/<emulator>/…         real files, anonymised
crates/gu-app/src/pads.rs             NEW  PadsSource, players state
crates/gu-app/src/prepare.rs          MODIFY: sources() adds PadsSource
crates/gu-app/src/cli.rs              MODIFY: --pads
crates/gu-app/src/settings.rs         MODIFY: InputSettings.hotkey_modifier, game_hotkeys
src-tauri/                            MODIFY: SDL3.dll bundled next to the exe; commands pads, set_player_one
ui/src/views/Players.svelte           NEW
ui/src/lib/settings/sections.ts       MODIFY: Commandes › Joueurs
docs/manual-tests/emulation-e2.md    NEW
```

---

### Task 1: Repeated INI keys (`Value::Many`)

PCSX2 and DuckStation bind one hotkey to several inputs with the same key repeated (`SaveStateToSlot = SDL-0/Back & SDL-0/RightShoulder` then `SaveStateToSlot = Keyboard/F2`).

**Files:**
- Modify: `crates/gu-emu/src/model.rs`, `crates/gu-emu/src/ini.rs`, `crates/gu-emu/src/toml.rs`, `crates/gu-emu/src/json.rs` (match arms)

- [ ] **Step 1: Failing tests**

In `ini.rs` tests:

```rust
    #[test]
    fn repeated_keys_read_and_write_as_one_value() {
        let text = "[Hotkeys]\nSaveStateToSlot = A\nSaveStateToSlot = B\nOther = x\n";
        let mut i = Ini::parse(text, Sep::Spaced);
        let k = KeyPath::new(&["Hotkeys", "SaveStateToSlot"]);
        assert_eq!(i.get(&k), Some(Value::Many(vec!["A".into(), "B".into()])));
        i.set(&k, &Value::Many(vec!["C".into(), "D".into(), "E".into()])).unwrap();
        assert_eq!(i.render(), "[Hotkeys]\nSaveStateToSlot = C\nSaveStateToSlot = D\nSaveStateToSlot = E\nOther = x\n");
        i.set(&k, &Value::str("F")).unwrap();
        assert_eq!(i.render(), "[Hotkeys]\nSaveStateToSlot = F\nOther = x\n");
    }
```

In `model.rs` tests:

```rust
    #[test]
    fn many_compares_as_lines() {
        assert_eq!(Value::Many(vec!["a".into(), "b".into()]).text().as_deref(), Some("a\nb"));
    }
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-emu`
Expected: FAIL to compile (`Value::Many`).

- [ ] **Step 3: Implement**

`model.rs`: add the variant `Many(Vec<String>)` to `Value` (serde keeps working: `{"t":"many","v":[…]}`), and in `text()` the arm `Value::Many(v) => Some(v.join("\n")),`. In `toml.rs` and `json.rs`, `Value::Many` is not a scalar: return `Err(EditError::NotScalar(key.joined()))` from `set`.

`ini.rs`: in `get`, collect every matching line of the section:

```rust
    fn get(&self, key: &KeyPath) -> Option<Value> {
        let (section, k) = split(key).ok()?;
        let (a, b) = self.body(section).ok()?;
        let vals: Vec<String> = (a..b)
            .filter_map(|i| key_value(&self.text.lines[i]).filter(|(kk, _, _)| *kk == k).map(|(_, v, _)| v.to_string()))
            .collect();
        match vals.len() {
            0 => None,
            1 => Some(Value::Str(vals.into_iter().next().unwrap())),
            _ => Some(Value::Many(vals)),
        }
    }
```

In `set`, for a present key: remember the index of the first occurrence and its separator, remove every occurrence, then insert the new lines (one for `Str`/`Int`/…, several for `Many`) at that index. For an absent key with `Many`, insert all lines where a single line would go. Replace the body of `set` accordingly:

```rust
    fn set(&mut self, key: &KeyPath, value: &Value) -> Result<(), EditError> {
        let (section, k) = split(key)?;
        let values: Vec<String> = match value {
            Value::Absent => Vec::new(),
            Value::Many(v) => v.clone(),
            other => vec![other.text().expect("not absent")],
        };
        let first = self.find(section, k);
        let sep = first
            .and_then(|i| key_value(&self.text.lines[i]).map(|(_, _, s)| s))
            .unwrap_or(self.sep);
        while let Some(i) = self.find(section, k) {
            self.text.lines.remove(i);
        }
        if values.is_empty() {
            return Ok(());
        }
        let lines: Vec<String> = values.iter().map(|v| self.line(k, v, sep)).collect();
        let at = match (first, self.body(section)) {
            (Some(i), _) => i,
            (None, Ok((a, b))) => (a..b)
                .rev()
                .find(|&i| !self.text.lines[i].trim().is_empty())
                .map_or(a, |i| i + 1),
            (None, Err(())) => {
                let s = section.expect("the root body always exists");
                if self.text.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    self.text.lines.push(String::new());
                }
                self.text.lines.push(format!("[{s}]"));
                self.text.lines.len()
            }
        };
        for (n, l) in lines.into_iter().enumerate() {
            self.text.lines.insert(at + n, l);
        }
        Ok(())
    }
```

- [ ] **Step 4: Run all `gu-emu` tests**

Run: `~/.cargo/bin/cargo test -p gu-emu`
Expected: all pass (the E0 INI tests still pass: single values behave as before).

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu
git commit -m "feat(emu): repeated INI keys as one value"
```

---

### Task 2: Fixtures and templates from the verified configs

**Files:**
- Create: `crates/gu-pads/tests/fixtures/…`, `crates/gu-pads/templates/…`

This task copies files; no code. All paths below are on Wabfall's PC (Scoop). Remove anything personal (user names in paths are fine to replace by `USER`; RetroAchievements tokens, if present, must be deleted).

- [ ] **Step 1: Copy the fixtures (files as each emulator writes them)**

```bash
P=~/scoop/persist; F=crates/gu-pads/tests/fixtures
mkdir -p $F/{retroarch,pcsx2,duckstation,dolphin,azahar,eden,ryujinx,cemu,rpcs3,xemu}
cp $P/retroarch/retroarch.cfg                          $F/retroarch/retroarch.cfg
cp $P/pcsx2/inis/PCSX2.ini                             $F/pcsx2/PCSX2.ini
cp $P/dolphin/User/Config/{GCPadNew,WiimoteNew,Hotkeys,Dolphin}.ini $F/dolphin/
cp $P/azahar/user/config/qt-config.ini                 $F/azahar/qt-config.ini
cp $P/eden/user/config/qt-config.ini                   $F/eden/qt-config.ini
cp $P/cemu/controllerProfiles/controller0.xml          $F/cemu/controller0.xml
cp $P/rpcs3/config/input_configs/global/Default.yml    $F/rpcs3/Default.yml
cp $P/xemu/xemu.toml                                   $F/xemu/xemu.toml
cp ~/Games/ryujinx/portable/Config.json                $F/ryujinx/Config.json
```

For DuckStation (not installed at Wabfall's): install it in a temporary folder, start it once, close it, and copy its `settings.ini` to `$F/duckstation/settings.ini`.

Then: `grep -rliE "token|password|apitoken" crates/gu-pads/tests/fixtures` and delete the values found (keep the keys, empty values).

- [ ] **Step 2: Extract the templates**

A template is the verified block an adapter writes, with placeholders. Placeholders: `{GUID}` (SDL GUID string), `{GUID_NOCRC}` (characters 4–7 set to `0000`), `{PORT}`, `{NAME}` (SDL name), `{INDEX}`, `{RYU_ID}`, `{MOTION}`.

- `templates/eden-player.txt`: every `player_0_…=` line of `$F/eden/qt-config.ini` that contains `engine:sdl` (buttons, sticks, motion), with `player_0_` replaced by `player_{N}_`, the GUID by `{GUID_NOCRC}`, `port:0` by `port:{PORT}`.
- `templates/azahar-controls.txt`: every line of the `[Controls]` section of `$F/azahar/qt-config.ini` containing `engine:sdl`, GUID replaced by `{GUID}`.
- `templates/cemu-sdl.xml`: `$F/cemu/controller0.xml` with the `<uuid>` content replaced by `{INDEX}_{GUID}`, `<display_name>` by `{NAME}`, and `<motion>…</motion>` by `<motion>{MOTION}</motion>`.
- `templates/rpcs3-player.yml`: the `Player 1 Input:` block of `$F/rpcs3/Default.yml` (to the next `Player 2 Input:`), with `Device: …` replaced by `Device: {NAME} {INDEX}` and `Player 1` by `Player {N}`.
- `templates/ryujinx-pad.json`: the `RYUJINX_PAD` dictionary of `ref-configs/pc/manette-bascule.py` as JSON, `"id": "{RYU_ID}"`, `"player_index": "Player{N}"`.

- [ ] **Step 3: Commit**

```bash
git add crates/gu-pads
git commit -m "test(pads): fixtures and templates from the verified configurations"
```

---

### Task 3: `gu-pads` model, hotkeys and the layout rule

**Files:**
- Create: `crates/gu-pads/Cargo.toml`, `crates/gu-pads/src/lib.rs`, `crates/gu-pads/src/model.rs`
- Modify: workspace `Cargo.toml` (`gu-pads = { path = "crates/gu-pads" }`, `libloading = "0.8"`)

- [ ] **Step 1: Crate**

`crates/gu-pads/Cargo.toml`:

```toml
[package]
name = "gu-pads"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gu-emu.workspace = true
libloading.workspace = true
serde.workspace = true
serde_json.workspace = true
ts-rs.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`src/lib.rs`:

```rust
//! Pads for the emulators (spec emulation §6): who is plugged in as SDL sees it, which
//! player each pad is, and what to write in each emulator.

pub mod adapters;
pub mod model;
pub mod players;
pub mod sdl;

pub use model::{Btn, Hotkeys, Pad, PadType, Player};
```

- [ ] **Step 2: Failing tests**

`src/model.rs`:

```rust
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PadType {
    Xbox,
    Ps4,
    Ps5,
    SwitchPro,
    Other,
}

/// One pad as SDL sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Pad {
    pub name: String,
    /// GUID with SDL's RawInput driver allowed (xemu, RPCS3, Azahar, Cemu, Ryujinx).
    pub guid_raw: String,
    /// GUID with RawInput off (XInput driver for Xbox pads): Eden.
    pub guid_xinput: String,
    pub vendor: u16,
    pub product: u16,
    pub kind: PadType,
    pub sensors: bool,
    /// Index in SDL's enumeration (RawInput off), as PCSX2 and DuckStation number them.
    pub index: u32,
    /// XInput user slot, for XInput pads (Dolphin's `XInput/<n>/Gamepad`).
    pub xinput_slot: Option<u32>,
}

/// A player and the pad they hold. `n` is 1 to 4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Player {
    pub n: u8,
    pub pad: Pad,
}

/// Buttons by position (Xbox names): `South` is the bottom face button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Btn {
    South,
    East,
    West,
    North,
    Back,
    Start,
    Lb,
    Rb,
    Lt,
    Rt,
    L3,
    R3,
    Up,
    Down,
    Left,
    Right,
}

/// Common shortcuts (spec emulation §6.3): `modifier` + button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Hotkeys {
    pub modifier: Btn,
    pub menu: Btn,
    pub save: Btn,
    pub load: Btn,
    pub slot_prev: Btn,
    pub slot_next: Btn,
    pub fast_forward: Btn,
    pub rewind: Btn,
    pub pause: Btn,
    pub screenshot: Btn,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            modifier: Btn::Back,
            menu: Btn::North,
            save: Btn::Rb,
            load: Btn::Lb,
            slot_prev: Btn::Left,
            slot_next: Btn::Right,
            fast_forward: Btn::Rt,
            rewind: Btn::Lt,
            pause: Btn::West,
            screenshot: Btn::East,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nintendo_pads_on_nintendo_consoles_go_by_label() {
        assert_eq!(confirm_button(PadType::SwitchPro, true), Btn::East);
        assert_eq!(confirm_button(PadType::SwitchPro, false), Btn::South);
        assert_eq!(confirm_button(PadType::Xbox, true), Btn::South);
    }

    #[test]
    fn guid_without_crc() {
        assert_eq!(no_crc("030012345e0400008e02000014017801"), "030000005e0400008e02000014017801");
        assert_eq!(no_crc("0300b7e67e0500000920000000006803"), "030000007e0500000920000000006803");
    }

    #[test]
    fn hotkeys_default_to_the_save_nas_memo() {
        let h = Hotkeys::default();
        assert_eq!((h.modifier, h.save, h.load, h.fast_forward), (Btn::Back, Btn::Rb, Btn::Lb, Btn::Rt));
    }
}
```

- [ ] **Step 3: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-pads model`
Expected: FAIL to compile (`confirm_button`, `no_crc`).

- [ ] **Step 4: Implement**

```rust
/// The pad button that presses the console's "A" (spec emulation §3, layout): by label for a
/// Nintendo pad on a Nintendo console (A is on the right), by position otherwise.
pub fn confirm_button(pad: PadType, nintendo_console: bool) -> Btn {
    if pad == PadType::SwitchPro && nintendo_console {
        Btn::East
    } else {
        Btn::South
    }
}

/// A GUID with the CRC of the name (characters 4–7) zeroed, as Eden stores it.
pub fn no_crc(guid: &str) -> String {
    if guid.len() != 32 {
        return guid.to_string();
    }
    format!("{}0000{}", &guid[..4], &guid[8..])
}

impl PadType {
    pub fn from_vendor(vendor: u16, sdl_type: i32) -> Self {
        // SDL_GamepadType: 2 XBOX360, 3 XBOXONE, 4 PS3, 5 PS4, 6 PS5, 7 SWITCH_PRO.
        match (sdl_type, vendor) {
            (2 | 3, _) | (_, 0x045e) => PadType::Xbox,
            (5, _) => PadType::Ps4,
            (6, _) => PadType::Ps5,
            (7, _) | (_, 0x057e) => PadType::SwitchPro,
            (_, 0x054c) => PadType::Ps4,
            _ => PadType::Other,
        }
    }
}
```

Check the SDL_GamepadType numbers in `SDL3/SDL_gamepad.h` of the SDL version shipped (Task 4) and fix the match if they differ.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-pads model`
Expected: 3 passed.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates/gu-pads
git commit -m "feat(pads): model, layout rule, common hotkeys"
```

---

### Task 4: SDL 3 loader

**Files:**
- Modify: `crates/gu-pads/src/sdl.rs`
- Modify: `src-tauri/tauri.conf.json` (bundle `SDL3.dll` as a resource next to the exe), `src-tauri/build.rs` or a script that downloads SDL3 for CI

- [ ] **Step 1: Ship SDL3.dll**

Download the official `SDL3-<version>-win32-x64.zip` from `https://github.com/libsdl-org/SDL/releases` (latest 3.2.x), check its SHA-256 against the release page, and put `SDL3.dll` in `src-tauri/resources/SDL3.dll` (committed; zlib licence allows it: add its `LICENSE.txt` as `src-tauri/resources/SDL3-LICENSE.txt`). In `tauri.conf.json`, `bundle.resources`: add `"resources/SDL3.dll": "./"` so the installer puts it next to `gameunite.exe`. For `cargo run` and tests, `gu-pads` looks next to the executable first, then in `GU_SDL3_DLL` (env), then lets Windows search (`SDL3.dll`).

- [ ] **Step 2: Failing tests (pure parts)**

`src/sdl.rs`:

```rust
//! Pads as SDL 3 sees them, `SDL3.dll` loaded at run time. Two passes, RawInput allowed then
//! not, give the GUID each emulator expects (spec emulation §6.1).

use crate::model::{Pad, PadType};
use std::ffi::{c_char, c_int, CStr, CString};
use std::path::PathBuf;

pub trait PadSource: Send + Sync {
    fn pads(&self) -> Vec<Pad>;
}

/// One pad of one pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub name: String,
    pub guid: String,
    pub vendor: u16,
    pub product: u16,
    pub sdl_type: i32,
    pub sensors: bool,
    pub player_index: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(name: &str, guid: &str, vendor: u16, product: u16) -> Seen {
        Seen { name: name.into(), guid: guid.into(), vendor, product, sdl_type: 0, sensors: false, player_index: -1 }
    }

    #[test]
    fn passes_are_matched_by_vendor_product_and_order() {
        let raw = vec![seen("Xbox 360 Controller", "raw-x1", 0x045e, 0x028e), seen("PS4 Controller", "raw-p", 0x054c, 0x09cc), seen("Xbox 360 Controller", "raw-x2", 0x045e, 0x028e)];
        let xin = vec![
            Seen { player_index: 0, ..seen("Xbox 360 Controller", "xin-x1", 0x045e, 0x028e) },
            seen("PS4 Controller", "xin-p", 0x054c, 0x09cc),
            Seen { player_index: 1, ..seen("Xbox 360 Controller", "xin-x2", 0x045e, 0x028e) },
        ];
        let pads = merge(&raw, &xin);
        assert_eq!(pads.len(), 3);
        assert_eq!((pads[0].guid_raw.as_str(), pads[0].guid_xinput.as_str(), pads[0].index), ("raw-x1", "xin-x1", 0));
        assert_eq!(pads[0].xinput_slot, Some(0));
        assert_eq!(pads[2].guid_xinput, "xin-x2");
        assert_eq!(pads[2].xinput_slot, Some(1));
        assert_eq!(pads[1].kind, PadType::Ps4);
        assert_eq!(pads[1].xinput_slot, None);
    }
}
```

- [ ] **Step 3: Run it to see it fail**

Run: `~/.cargo/bin/cargo test -p gu-pads sdl`
Expected: FAIL to compile (`merge`).

- [ ] **Step 4: Implement**

```rust
/// Pads of the XInput pass (RawInput off) in their order, with the GUID of the same pad in the
/// RawInput pass (n-th pad of the same vendor and product).
pub fn merge(raw: &[Seen], xinput: &[Seen]) -> Vec<Pad> {
    let mut used = vec![false; raw.len()];
    xinput
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let r = raw
                .iter()
                .enumerate()
                .find(|(j, r)| !used[*j] && r.vendor == x.vendor && r.product == x.product)
                .map(|(j, r)| {
                    used[j] = true;
                    r.guid.clone()
                })
                .unwrap_or_else(|| x.guid.clone());
            let kind = PadType::from_vendor(x.vendor, x.sdl_type);
            Pad {
                name: x.name.clone(),
                guid_raw: r,
                guid_xinput: x.guid.clone(),
                vendor: x.vendor,
                product: x.product,
                kind,
                sensors: x.sensors,
                index: i as u32,
                xinput_slot: (kind == PadType::Xbox && x.player_index >= 0).then_some(x.player_index as u32),
            }
        })
        .collect()
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlGuid {
    data: [u8; 16],
}

type JoyId = u32;

/// The real source: loads `SDL3.dll` each time (a few ms; never during a game).
pub struct Sdl3 {
    pub dll: PathBuf,
}

impl Sdl3 {
    pub fn locate() -> Self {
        let next_to_exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("SDL3.dll")))
            .filter(|p| p.is_file());
        let env = std::env::var_os("GU_SDL3_DLL").map(PathBuf::from);
        Self {
            dll: next_to_exe.or(env).unwrap_or_else(|| PathBuf::from("SDL3.dll")),
        }
    }

    /// One pass. `None` if SDL cannot start.
    fn pass(&self, rawinput: bool) -> Option<Vec<Seen>> {
        // SAFETY: the symbols are SDL 3's public C API, called with their documented types.
        unsafe {
            let lib = libloading::Library::new(&self.dll).ok()?;
            let set_hint: libloading::Symbol<unsafe extern "C" fn(*const c_char, *const c_char) -> bool> = lib.get(b"SDL_SetHint\0").ok()?;
            let init: libloading::Symbol<unsafe extern "C" fn(u32) -> bool> = lib.get(b"SDL_Init\0").ok()?;
            let quit: libloading::Symbol<unsafe extern "C" fn()> = lib.get(b"SDL_Quit\0").ok()?;
            let pump: libloading::Symbol<unsafe extern "C" fn()> = lib.get(b"SDL_PumpEvents\0").ok()?;
            let get_gamepads: libloading::Symbol<unsafe extern "C" fn(*mut c_int) -> *mut JoyId> = lib.get(b"SDL_GetGamepads\0").ok()?;
            let free: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void)> = lib.get(b"SDL_free\0").ok()?;
            let name_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> *const c_char> = lib.get(b"SDL_GetGamepadNameForID\0").ok()?;
            let guid_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> SdlGuid> = lib.get(b"SDL_GetGamepadGUIDForID\0").ok()?;
            let guid_str: libloading::Symbol<unsafe extern "C" fn(SdlGuid, *mut c_char, c_int)> = lib.get(b"SDL_GUIDToString\0").ok()?;
            let vendor_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> u16> = lib.get(b"SDL_GetGamepadVendorForID\0").ok()?;
            let product_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> u16> = lib.get(b"SDL_GetGamepadProductForID\0").ok()?;
            let type_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> c_int> = lib.get(b"SDL_GetGamepadTypeForID\0").ok()?;
            let player_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> c_int> = lib.get(b"SDL_GetGamepadPlayerIndexForID\0").ok()?;
            let open: libloading::Symbol<unsafe extern "C" fn(JoyId) -> *mut std::ffi::c_void> = lib.get(b"SDL_OpenGamepad\0").ok()?;
            let close: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void)> = lib.get(b"SDL_CloseGamepad\0").ok()?;
            let has_sensor: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void, c_int) -> bool> = lib.get(b"SDL_GamepadHasSensor\0").ok()?;

            let hint = |k: &str, v: &str| {
                let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
                set_hint(k.as_ptr(), v.as_ptr());
            };
            hint("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
            hint("SDL_JOYSTICK_RAWINPUT", if rawinput { "1" } else { "0" });
            const SDL_INIT_GAMEPAD: u32 = 0x2000;
            if !init(SDL_INIT_GAMEPAD) {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
            pump();
            let mut n: c_int = 0;
            let ids = get_gamepads(&mut n);
            let mut out = Vec::new();
            for i in 0..n.max(0) as usize {
                let id = *ids.add(i);
                let mut buf = [0 as c_char; 33];
                guid_str(guid_for(id), buf.as_mut_ptr(), 33);
                let gp = open(id);
                // SDL_SENSOR_ACCEL = 1, SDL_SENSOR_GYRO = 2
                let sensors = !gp.is_null() && has_sensor(gp, 1) && has_sensor(gp, 2);
                if !gp.is_null() {
                    close(gp);
                }
                let name = name_for(id);
                out.push(Seen {
                    name: if name.is_null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().into_owned() },
                    guid: CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned(),
                    vendor: vendor_for(id),
                    product: product_for(id),
                    sdl_type: type_for(id),
                    sensors,
                    player_index: player_for(id),
                });
            }
            if !ids.is_null() {
                free(ids.cast());
            }
            quit();
            Some(out)
        }
    }
}

impl PadSource for Sdl3 {
    fn pads(&self) -> Vec<Pad> {
        let (Some(raw), Some(xin)) = (self.pass(true), self.pass(false)) else {
            return Vec::new();
        };
        merge(&raw, &xin)
    }
}
```

`SDL_Init` returns `bool` in SDL 3 (it returned an int in SDL 2): keep the signature above, which matches SDL 3. The gamepad thread of `gu-input` (gilrs) is untouched.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-pads`
Expected: PASS.

- [ ] **Step 6: Compare with the verified GUIDs (Wabfall's PC)**

Add a temporary `#[test] #[ignore]` that prints `Sdl3::locate().pads()` with `GU_SDL3_DLL=src-tauri/resources/SDL3.dll`, run it with `-- --ignored --nocapture` with the Pro Controller and an Xbox pad plugged in, and compare: `guid_xinput` without CRC must equal the GUID in `player_0_…` of Eden's `qt-config.ini`; `guid_raw` must equal xemu's `gamepad_id`. Note any difference in the spec's decisions and adjust which GUID each adapter uses.

- [ ] **Step 7: Commit**

```bash
git add crates/gu-pads src-tauri
git commit -m "feat(pads): SDL 3 pads in two passes; SDL3.dll shipped"
```

---

### Task 5: Players

**Files:**
- Modify: `crates/gu-pads/src/players.rs`

- [ ] **Step 1: Failing tests**

```rust
//! Which pad is which player: order of connection, or the order the user chose
//! (`players.json`, a list of `guid|name` keys, player 1 first).

use crate::model::{Pad, Player};
use std::path::Path;

pub fn key(p: &Pad) -> String {
    format!("{}|{}", p.guid_raw, p.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PadType;

    fn pad(name: &str, guid: &str, index: u32) -> Pad {
        Pad { name: name.into(), guid_raw: guid.into(), guid_xinput: guid.into(), vendor: 0, product: 0, kind: PadType::Other, sensors: false, index, xinput_slot: None }
    }

    #[test]
    fn saved_order_first_then_connection_order() {
        let pads = vec![pad("A", "1", 0), pad("B", "2", 1), pad("C", "3", 2)];
        let saved = vec![key(&pads[2])];
        let players = assign(&pads, &saved);
        assert_eq!(players.iter().map(|p| (p.n, p.pad.name.as_str())).collect::<Vec<_>>(), vec![(1, "C"), (2, "A"), (3, "B")]);
    }

    #[test]
    fn at_most_four_players() {
        let pads: Vec<Pad> = (0..6).map(|i| pad(&i.to_string(), &i.to_string(), i)).collect();
        assert_eq!(assign(&pads, &[]).len(), 4);
    }

    #[test]
    fn making_a_pad_player_one() {
        let saved = make_first(&["x".into(), "y".into()], "y");
        assert_eq!(saved, vec!["y".to_string(), "x".to_string()]);
    }

    #[test]
    fn saves_and_loads() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("players.json");
        save(&p, &["a|b".into()]).unwrap();
        assert_eq!(load(&p), vec!["a|b".to_string()]);
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-pads players`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

```rust
pub fn assign(pads: &[Pad], saved: &[String]) -> Vec<Player> {
    let mut order: Vec<&Pad> = saved
        .iter()
        .filter_map(|k| pads.iter().find(|p| key(p) == *k))
        .collect();
    for p in pads {
        if !order.iter().any(|o| std::ptr::eq(*o, p)) {
            order.push(p);
        }
    }
    order
        .into_iter()
        .take(4)
        .enumerate()
        .map(|(i, p)| Player {
            n: i as u8 + 1,
            pad: p.clone(),
        })
        .collect()
}

pub fn make_first(saved: &[String], k: &str) -> Vec<String> {
    std::iter::once(k.to_string())
        .chain(saved.iter().filter(|s| *s != k).cloned())
        .collect()
}

pub fn load(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, order: &[String]) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(order).map_err(std::io::Error::other)?;
    gu_emu::apply::write_atomic(path, &text)
}
```

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-pads players`
Expected: 4 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-pads
git commit -m "feat(pads): player order"
```

---

### Task 6: Adapters PCSX2 and DuckStation

**Files:**
- Create: `crates/gu-pads/src/adapters/mod.rs`, `crates/gu-pads/src/adapters/pcsx2.rs`

- [ ] **Step 1: The dispatch module**

`src/adapters/mod.rs`:

```rust
//! Players and hotkeys → intents, one module per emulator.

pub mod azahar;
pub mod cemu;
pub mod dolphin;
pub mod eden;
pub mod pcsx2;
pub mod retroarch;
pub mod rpcs3;
pub mod ryujinx;
pub mod xemu;

use crate::model::{Hotkeys, Player};
use gu_emu::{Detected, Intent};

/// Context common to the adapters.
pub struct PadCtx<'a> {
    pub players: &'a [Player],
    pub hotkeys: &'a Hotkeys,
    /// ES-DE system of the game (`gc`, `wii`, `switch`…): layout rule and Wii profiles.
    pub system: &'a str,
    pub det: &'a Detected,
}

/// Consoles made by Nintendo (layout by label for a Nintendo pad).
pub fn nintendo_system(system: &str) -> bool {
    matches!(system, "nes" | "snes" | "n64" | "gb" | "gbc" | "gba" | "nds" | "n3ds" | "gc" | "wii" | "wiiu" | "switch" | "virtualboy" | "famicom" | "sfc")
}

/// Intents for the emulator of `ctx.det`; empty for an emulator without an adapter.
pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    if ctx.players.is_empty() {
        return Vec::new();
    }
    match ctx.det.def.id {
        "pcsx2" => pcsx2::intents(ctx, pcsx2::Flavor::Pcsx2),
        "duckstation" => pcsx2::intents(ctx, pcsx2::Flavor::DuckStation),
        "retroarch" => retroarch::intents(ctx),
        "dolphin" => dolphin::intents(ctx),
        "azahar" => azahar::intents(ctx),
        "eden" => eden::intents(ctx),
        "ryujinx" => ryujinx::intents(ctx),
        "cemu" => cemu::intents(ctx),
        "rpcs3" => rpcs3::intents(ctx),
        "xemu" => xemu::intents(ctx),
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod test_util {
    use crate::model::{Pad, PadType, Player};
    use gu_emu::{apply, detect, ApplyOpts, Detected, Intent, RealDirs, Registry};
    use std::path::{Path, PathBuf};

    pub fn xbox(index: u32) -> Pad {
        Pad {
            name: "Xbox 360 Controller".into(),
            guid_raw: "030000005e0400008e02000000007200".into(),
            guid_xinput: "030012345e0400008e02000014017801".into(),
            vendor: 0x045e,
            product: 0x028e,
            kind: PadType::Xbox,
            sensors: false,
            index,
            xinput_slot: Some(index),
        }
    }

    pub fn pro(index: u32) -> Pad {
        Pad {
            name: "Nintendo Switch Pro Controller".into(),
            guid_raw: "0300b7e67e0500000920000000006803".into(),
            guid_xinput: "0300b7e67e0500000920000000006803".into(),
            vendor: 0x057e,
            product: 0x2009,
            kind: PadType::SwitchPro,
            sensors: true,
            index,
            xinput_slot: None,
        }
    }

    pub fn players(pads: Vec<Pad>) -> Vec<Player> {
        pads.into_iter().enumerate().map(|(i, pad)| Player { n: i as u8 + 1, pad }).collect()
    }

    /// A portable install of `exe` in a temp folder, with `files` (relative path, fixture) copied in.
    pub fn install(exe: &str, markers: &[&str], files: &[(&str, &str)]) -> (tempfile::TempDir, Detected) {
        let d = tempfile::tempdir().unwrap();
        let fx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
        std::fs::write(d.path().join(exe), b"").unwrap();
        for m in markers {
            let p = d.path().join(m);
            if m.contains('.') {
                std::fs::write(p, b"").unwrap();
            } else {
                std::fs::create_dir_all(p).unwrap();
            }
        }
        for (rel, fixture) in files {
            let to = d.path().join(rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(fx.join(fixture), to).unwrap();
        }
        let det = detect(&d.path().join(exe), &RealDirs).unwrap();
        (d, det)
    }

    /// Applies the intents for real; returns the file's new text.
    pub fn applied(det: &Detected, intents: &[Intent], file: &Path) -> String {
        let mut reg = Registry::default();
        let r = apply(det, intents, &mut reg, &ApplyOpts { dry_run: false, is_running: &|_| false, env: &RealDirs, now: 0 });
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        std::fs::read_to_string(file).unwrap()
    }
}
```

Create the other adapter modules as `pub fn intents(_: &super::PadCtx) -> Vec<gu_emu::Intent> { Vec::new() }` until their task.

- [ ] **Step 2: Failing tests**

`src/adapters/pcsx2.rs`:

```rust
//! PCSX2 (`[Pad1..4]`, `[Hotkeys]` of PCSX2.ini) and DuckStation (`settings.ini`): bindings
//! `SDL-<index>/<input>`, chords `A & B`, a hotkey repeated for pad and keyboard.

use super::PadCtx;
use crate::model::{Btn, Player};
use gu_emu::{Domain, Intent, KeyPath, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Pcsx2,
    DuckStation,
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn pcsx2_player_one_and_hotkeys() {
        let (d, det) = install("pcsx2-qt.exe", &["portable.ini"], &[("inis/PCSX2.ini", "pcsx2/PCSX2.ini")]);
        let p = players(vec![xbox(0), xbox(1)]);
        let i = all(&PadCtx { players: &p, hotkeys: &Hotkeys::default(), system: "ps2", det: &det });
        let text = applied(&det, &i, &d.path().join("inis/PCSX2.ini"));
        assert!(text.contains("[Pad1]"));
        assert!(text.contains("Cross = SDL-0/FaceSouth"));
        assert!(text.contains("L2 = SDL-0/+LeftTrigger"));
        assert!(text.contains("LUp = SDL-0/-LeftY"));
        assert!(text.contains("[Pad2]") && text.contains("Cross = SDL-1/FaceSouth"));
        assert!(text.contains("SaveStateToSlot = SDL-0/Back & SDL-0/RightShoulder\nSaveStateToSlot = Keyboard/F2")
            || text.contains("SaveStateToSlot = SDL-0/Back & SDL-0/RightShoulder\r\nSaveStateToSlot = Keyboard/F2"));
        assert!(text.contains("HoldTurbo = SDL-0/Back & SDL-0/+RightTrigger"));
    }

    #[test]
    fn duckstation_uses_its_own_names() {
        let (d, det) = install("duckstation-qt-x64-ReleaseLTCG.exe", &["portable.txt"], &[("settings.ini", "duckstation/settings.ini")]);
        let p = players(vec![xbox(0)]);
        let i = all(&PadCtx { players: &p, hotkeys: &Hotkeys::default(), system: "psx", det: &det });
        let text = applied(&det, &i, &d.path().join("settings.ini"));
        assert!(text.contains("Type = AnalogController"));
        assert!(text.contains("FastForward = SDL-0/Back & SDL-0/+RightTrigger"));
        assert!(text.contains("Rewind = SDL-0/Back & SDL-0/+LeftTrigger"));
    }
}
```

- [ ] **Step 3: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-pads pcsx2`
Expected: FAIL (empty intents).

- [ ] **Step 4: Implement**

```rust
/// SDL input names shared by PCSX2 and DuckStation.
fn input(b: Btn) -> &'static str {
    match b {
        Btn::South => "FaceSouth",
        Btn::East => "FaceEast",
        Btn::West => "FaceWest",
        Btn::North => "FaceNorth",
        Btn::Back => "Back",
        Btn::Start => "Start",
        Btn::Lb => "LeftShoulder",
        Btn::Rb => "RightShoulder",
        Btn::Lt => "+LeftTrigger",
        Btn::Rt => "+RightTrigger",
        Btn::L3 => "LeftStick",
        Btn::R3 => "RightStick",
        Btn::Up => "DPadUp",
        Btn::Down => "DPadDown",
        Btn::Left => "DPadLeft",
        Btn::Right => "DPadRight",
    }
}

fn pad_keys(f: Flavor, p: &Player) -> Vec<(&'static str, String)> {
    let s = |x: &str| format!("SDL-{}/{x}", p.pad.index);
    let mut v = vec![
        ("Type", match f { Flavor::Pcsx2 => "DualShock2", Flavor::DuckStation => "AnalogController" }.to_string()),
        ("Up", s("DPadUp")), ("Down", s("DPadDown")), ("Left", s("DPadLeft")), ("Right", s("DPadRight")),
        ("Cross", s("FaceSouth")), ("Circle", s("FaceEast")), ("Square", s("FaceWest")), ("Triangle", s("FaceNorth")),
        ("Select", s("Back")), ("Start", s("Start")),
        ("L1", s("LeftShoulder")), ("R1", s("RightShoulder")), ("L2", s("+LeftTrigger")), ("R2", s("+RightTrigger")),
        ("L3", s("LeftStick")), ("R3", s("RightStick")),
        ("LUp", s("-LeftY")), ("LDown", s("+LeftY")), ("LLeft", s("-LeftX")), ("LRight", s("+LeftX")),
        ("RUp", s("-RightY")), ("RDown", s("+RightY")), ("RLeft", s("-RightX")), ("RRight", s("+RightX")),
        ("SmallMotor", s("SmallMotor")), ("LargeMotor", s("LargeMotor")),
    ];
    if f == Flavor::DuckStation {
        v.push(("Analog", s("Guide")));
    }
    v
}

pub fn intents(ctx: &PadCtx, f: Flavor) -> Vec<Intent> {
    let mut out = Vec::new();
    for p in ctx.players {
        let section = format!("Pad{}", p.n);
        for (k, v) in pad_keys(f, p) {
            out.push(Intent::new("main", KeyPath::new(&[section.as_str(), k]), Value::Str(v), Domain::Pads, format!("joueur {} : {}", p.n, p.pad.name)));
        }
    }
    let one = &ctx.players[0];
    let h = ctx.hotkeys;
    let chord = |b: Btn| format!("SDL-{0}/{1} & SDL-{0}/{2}", one.pad.index, input(h.modifier), input(b));
    let names: &[(&str, Btn, &str)] = match f {
        Flavor::Pcsx2 => &[
            ("OpenPauseMenu", h.menu, "F1"), ("SaveStateToSlot", h.save, "F2"), ("LoadStateFromSlot", h.load, "F4"),
            ("PreviousSaveStateSlot", h.slot_prev, "F6"), ("NextSaveStateSlot", h.slot_next, "F7"),
            ("HoldTurbo", h.fast_forward, ""), ("TogglePause", h.pause, "P"), ("Screenshot", h.screenshot, "F8"),
        ],
        Flavor::DuckStation => &[
            ("OpenPauseMenu", h.menu, "F1"), ("SaveSelectedSaveState", h.save, "F2"), ("LoadSelectedSaveState", h.load, "F4"),
            ("SelectPreviousSaveStateSlot", h.slot_prev, "F6"), ("SelectNextSaveStateSlot", h.slot_next, "F7"),
            ("FastForward", h.fast_forward, "Space"), ("Rewind", h.rewind, ""), ("TogglePause", h.pause, "P"), ("Screenshot", h.screenshot, "F8"),
        ],
    };
    for (name, b, key) in names {
        let mut v = vec![chord(*b)];
        if !key.is_empty() {
            v.push(format!("Keyboard/{key}"));
        }
        let value = if v.len() == 1 { Value::Str(v.remove(0)) } else { Value::Many(v) };
        out.push(Intent::new("main", KeyPath::new(&["Hotkeys", name]), value, Domain::Pads, "raccourcis communs"));
    }
    out
}
```

PCSX2 has no rewind; its fast forward on the keyboard stays `ToggleTurbo = Keyboard/Space`, not touched here. Check DuckStation's hotkey names against its `settings.ini` fixture (they appear once a hotkey is bound in its UI); fix the table if they differ.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-pads pcsx2`
Expected: 2 passed.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-pads
git commit -m "feat(pads): PCSX2 and DuckStation adapter"
```

---

### Task 7: Adapter RetroArch

**Files:**
- Modify: `crates/gu-pads/src/adapters/retroarch.rs`

- [ ] **Step 1: Failing test**

```rust
//! RetroArch: SDL2 driver, the mapping comes from RetroArch's own autoconfig profiles; GameUnite
//! sets the pad of each player and the hotkeys (SDL GameController button numbers).

use super::PadCtx;
use crate::model::Btn;
use gu_emu::{Domain, Intent, KeyPath, Value};

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn players_and_hotkeys() {
        let (d, det) = install("retroarch.exe", &[], &[("retroarch.cfg", "retroarch/retroarch.cfg")]);
        let p = players(vec![xbox(0), pro(1)]);
        let i = all(&PadCtx { players: &p, hotkeys: &Hotkeys::default(), system: "snes", det: &det });
        let text = applied(&det, &i, &d.path().join("retroarch.cfg"));
        for line in [
            "input_joypad_driver = \"sdl2\"",
            "input_player1_joypad_index = \"0\"",
            "input_player2_joypad_index = \"1\"",
            "input_enable_hotkey_btn = \"4\"",
            "input_save_state_btn = \"10\"",
            "input_load_state_btn = \"9\"",
            "input_hold_fast_forward_axis = \"+5\"",
            "input_rewind_axis = \"+4\"",
            "input_menu_toggle_btn = \"3\"",
            "input_pause_toggle_btn = \"2\"",
            "input_screenshot_btn = \"1\"",
            "input_state_slot_decrease_btn = \"13\"",
            "input_state_slot_increase_btn = \"14\"",
        ] {
            assert!(text.contains(line), "{line}");
        }
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `~/.cargo/bin/cargo test -p gu-pads retroarch`
Expected: FAIL.

- [ ] **Step 3: Implement**

```rust
/// `(button number, axis)`: SDL GameController numbering used by RetroArch's sdl2 driver.
fn code(b: Btn) -> (Option<u8>, Option<&'static str>) {
    match b {
        Btn::South => (Some(0), None),
        Btn::East => (Some(1), None),
        Btn::West => (Some(2), None),
        Btn::North => (Some(3), None),
        Btn::Back => (Some(4), None),
        Btn::Start => (Some(6), None),
        Btn::L3 => (Some(7), None),
        Btn::R3 => (Some(8), None),
        Btn::Lb => (Some(9), None),
        Btn::Rb => (Some(10), None),
        Btn::Up => (Some(11), None),
        Btn::Down => (Some(12), None),
        Btn::Left => (Some(13), None),
        Btn::Right => (Some(14), None),
        Btn::Lt => (None, Some("+4")),
        Btn::Rt => (None, Some("+5")),
    }
}

fn cfg(key: &str, v: impl Into<String>, reason: &str) -> Intent {
    Intent::new("main", KeyPath::new(&[key]), Value::Str(v.into()), Domain::Pads, reason)
}

/// A hotkey: `_btn` or `_axis`, the other one cleared.
fn hotkey(out: &mut Vec<Intent>, name: &str, b: Btn) {
    let (btn, axis) = code(b);
    out.push(cfg(&format!("input_{name}_btn"), btn.map_or("nul".to_string(), |n| n.to_string()), "raccourcis communs"));
    out.push(cfg(&format!("input_{name}_axis"), axis.unwrap_or("nul"), "raccourcis communs"));
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = vec![cfg("input_joypad_driver", "sdl2", "manettes par SDL")];
    for p in ctx.players {
        out.push(cfg(&format!("input_player{}_joypad_index", p.n), p.pad.index.to_string(), &format!("joueur {} : {}", p.n, p.pad.name)));
    }
    let h = ctx.hotkeys;
    let (m, _) = code(h.modifier);
    out.push(cfg("input_enable_hotkey_btn", m.map_or("nul".into(), |n| n.to_string()), "raccourcis communs"));
    hotkey(&mut out, "menu_toggle", h.menu);
    hotkey(&mut out, "save_state", h.save);
    hotkey(&mut out, "load_state", h.load);
    hotkey(&mut out, "state_slot_decrease", h.slot_prev);
    hotkey(&mut out, "state_slot_increase", h.slot_next);
    hotkey(&mut out, "hold_fast_forward", h.fast_forward);
    hotkey(&mut out, "rewind", h.rewind);
    hotkey(&mut out, "pause_toggle", h.pause);
    hotkey(&mut out, "screenshot", h.screenshot);
    out
}
```

RetroArch keeps handling its own exit (`quit_press_twice`, Select + Start): not written here, GameUnite's `self_exit_emulators` lists it.

- [ ] **Step 4: Run the test**

Run: `~/.cargo/bin/cargo test -p gu-pads retroarch`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-pads
git commit -m "feat(pads): RetroArch adapter"
```

---

### Task 8: Adapter Dolphin

**Files:**
- Modify: `crates/gu-pads/src/adapters/dolphin.rs`

Reference: `ref-configs/pc/dolphin-manettes.py` (`profils`, `SEULE`): one device per player, commands without device names, Pro Controller by label, others by position.

- [ ] **Step 1: Failing test**

```rust
//! Dolphin: GCPadNew.ini, WiimoteNew.ini (Classic Controller), Hotkeys.ini. One device per
//! player: `XInput/<slot>/Gamepad` for an XInput pad, else `SDL/<n>/<name>`.

use super::PadCtx;
use crate::model::{Btn, PadType, Player};
use gu_emu::{Domain, Intent, KeyPath, Value};

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn gamecube_wii_and_hotkeys() {
        let files = [
            ("User/Config/GCPadNew.ini", "dolphin/GCPadNew.ini"),
            ("User/Config/WiimoteNew.ini", "dolphin/WiimoteNew.ini"),
            ("User/Config/Hotkeys.ini", "dolphin/Hotkeys.ini"),
            ("User/Config/Dolphin.ini", "dolphin/Dolphin.ini"),
        ];
        let (d, det) = install("Dolphin.exe", &["portable.txt"], &files);
        let p = players(vec![xbox(0), pro(0)]);
        let i = all(&PadCtx { players: &p, hotkeys: &Hotkeys::default(), system: "gc", det: &det });
        let gc = applied(&det, &i, &d.path().join("User/Config/GCPadNew.ini"));
        assert!(gc.contains("[GCPad1]"));
        assert!(gc.contains("Device = XInput/0/Gamepad"));
        assert!(gc.contains("Buttons/A = `Button A`"), "Xbox: GameCube A on the bottom button");
        assert!(gc.contains("Device = SDL/0/Nintendo Switch Pro Controller"));
        assert!(gc.contains("Buttons/A = `Button E`"), "Pro Controller: by label");
        assert!(gc.contains("Main Stick/Up = `Left Y+`"));
        let main = std::fs::read_to_string(d.path().join("User/Config/Dolphin.ini")).unwrap();
        assert!(main.contains("SIDevice0 = 6") && main.contains("SIDevice1 = 6"));
        assert!(main.contains("BackgroundInput = True"));
        let hk = std::fs::read_to_string(d.path().join("User/Config/Hotkeys.ini")).unwrap();
        assert!(hk.contains("Save State/Save to Selected Slot = (`Back` & `Shoulder R`) | `DInput/0/Keyboard Mouse:F2`"));
    }
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `~/.cargo/bin/cargo test -p gu-pads dolphin`
Expected: FAIL.

- [ ] **Step 3: Implement**

```rust
fn device(p: &Player) -> String {
    match p.pad.xinput_slot {
        Some(s) => format!("XInput/{s}/Gamepad"),
        None => format!("SDL/0/{}", p.pad.name),
    }
}

/// Dolphin's input names: XInput names the face buttons by label, SDL by position.
fn name(p: &Player, b: Btn) -> &'static str {
    let xinput = p.pad.xinput_slot.is_some();
    match b {
        Btn::South => if xinput { "Button A" } else { "Button S" },
        Btn::East => if xinput { "Button B" } else { "Button E" },
        Btn::West => if xinput { "Button X" } else { "Button W" },
        Btn::North => if xinput { "Button Y" } else { "Button N" },
        Btn::Back => "Back",
        Btn::Start => "Start",
        Btn::Lb => "Shoulder L",
        Btn::Rb => "Shoulder R",
        Btn::Lt => "Trigger L",
        Btn::Rt => "Trigger R",
        Btn::L3 => "Thumb L",
        Btn::R3 => "Thumb R",
        Btn::Up => "Pad N",
        Btn::Down => "Pad S",
        Btn::Left => "Pad W",
        Btn::Right => "Pad E",
    }
}

fn q(s: &str) -> String {
    format!("`{s}`")
}

/// GameCube/Classic face buttons: `(A, B, X, Y)`; by label for a Pro Controller.
fn faces(p: &Player) -> [Btn; 4] {
    if p.pad.kind == PadType::SwitchPro {
        [Btn::East, Btn::South, Btn::North, Btn::West]
    } else {
        [Btn::South, Btn::West, Btn::East, Btn::North]
    }
}

fn sticks(group: &str, right: bool) -> Vec<(String, String)> {
    let a = if right { "Right" } else { "Left" };
    vec![
        (format!("{group}/Up"), q(&format!("{a} Y+"))),
        (format!("{group}/Down"), q(&format!("{a} Y-"))),
        (format!("{group}/Left"), q(&format!("{a} X-"))),
        (format!("{group}/Right"), q(&format!("{a} X+"))),
    ]
}

fn dpad(p: &Player, group: &str) -> Vec<(String, String)> {
    [("Up", Btn::Up), ("Down", Btn::Down), ("Left", Btn::Left), ("Right", Btn::Right)]
        .into_iter()
        .map(|(d, b)| (format!("{group}/{d}"), q(name(p, b))))
        .collect()
}

fn gc(p: &Player) -> Vec<(String, String)> {
    let [a, b, x, y] = faces(p);
    let mut v = vec![
        ("Device".to_string(), device(p)),
        ("Buttons/A".into(), q(name(p, a))),
        ("Buttons/B".into(), q(name(p, b))),
        ("Buttons/X".into(), q(name(p, x))),
        ("Buttons/Y".into(), q(name(p, y))),
        ("Buttons/Z".into(), q(name(p, Btn::Rb))),
        ("Buttons/Start".into(), q(name(p, Btn::Start))),
        ("Triggers/L".into(), q(name(p, Btn::Lt))),
        ("Triggers/R".into(), q(name(p, Btn::Rt))),
        ("Triggers/L-Analog".into(), q(name(p, Btn::Lt))),
        ("Triggers/R-Analog".into(), q(name(p, Btn::Rt))),
        ("Rumble/Motor".into(), format!("{} | {}", q("Motor L"), q("Motor R"))),
    ];
    v.extend(sticks("Main Stick", false));
    v.extend(sticks("C-Stick", true));
    v.extend(dpad(p, "D-Pad"));
    v
}

fn classic(p: &Player) -> Vec<(String, String)> {
    let [a, b, x, y] = faces(p);
    let mut v = vec![
        ("Device".to_string(), device(p)),
        ("Source".into(), "1".into()),
        ("Extension".into(), "Classic".into()),
        ("Classic/Buttons/A".into(), q(name(p, a))),
        ("Classic/Buttons/B".into(), q(name(p, b))),
        ("Classic/Buttons/X".into(), q(name(p, x))),
        ("Classic/Buttons/Y".into(), q(name(p, y))),
        ("Classic/Buttons/ZL".into(), q(name(p, Btn::Lt))),
        ("Classic/Buttons/ZR".into(), q(name(p, Btn::Rt))),
        ("Classic/Buttons/-".into(), q(name(p, Btn::Back))),
        ("Classic/Buttons/+".into(), q(name(p, Btn::Start))),
        ("Classic/Triggers/L".into(), q(name(p, Btn::Lb))),
        ("Classic/Triggers/R".into(), q(name(p, Btn::Rb))),
        ("Classic/Triggers/L-Analog".into(), q(name(p, Btn::Lb))),
        ("Classic/Triggers/R-Analog".into(), q(name(p, Btn::Rb))),
    ];
    v.extend(sticks("Classic/Left Stick", false));
    v.extend(sticks("Classic/Right Stick", true));
    v.extend(dpad(p, "Classic/D-Pad"));
    v
}

fn kb(k: &str) -> String {
    format!("`DInput/0/Keyboard Mouse:{k}`")
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<Intent>, role: &'static str, sec: &str, k: &str, v: String, why: &str| {
        out.push(Intent::new(role, KeyPath::new(&[sec, k]), Value::Str(v), Domain::Pads, why));
    };
    for p in ctx.players {
        let why = format!("joueur {} : {}", p.n, p.pad.name);
        for (k, v) in gc(p) {
            push(&mut out, "gcpad", &format!("GCPad{}", p.n), &k, v, &why);
        }
        for (k, v) in classic(p) {
            push(&mut out, "wiimote", &format!("Wiimote{}", p.n), &k, v, &why);
        }
        push(&mut out, "main", "Core", &format!("SIDevice{}", p.n - 1), "6".into(), &why);
    }
    push(&mut out, "main", "Input", "BackgroundInput", "True".into(), "manette même sans le focus");
    let one = &ctx.players[0];
    let h = ctx.hotkeys;
    let chord = |b: Btn, key: &str| format!("({} & {}) | {}", q(name(one, h.modifier)), q(name(one, b)), kb(key));
    push(&mut out, "hotkeys", "Hotkeys", "Device", device(one), "raccourcis communs");
    for (k, b, key) in [
        ("Save State/Save to Selected Slot", h.save, "F2"),
        ("Load State/Load from Selected Slot", h.load, "F4"),
        ("Other State Hotkeys/Decrease Selected State Slot", h.slot_prev, "F6"),
        ("Other State Hotkeys/Increase Selected State Slot", h.slot_next, "F7"),
        ("Emulation Speed/Disable Emulation Speed Limit", h.fast_forward, "SPACE"),
        ("General/Take Screenshot", h.screenshot, "F8"),
        ("General/Toggle Pause", h.pause, "P"),
    ] {
        push(&mut out, "hotkeys", "Hotkeys", k, chord(b, key), "raccourcis communs");
    }
    out
}
```

`SIDevice` 6 = standard controller. Check the section of `SIDevice*` and `BackgroundInput` in the `Dolphin.ini` fixture (`[Core]` and `[Input]`?) and fix the sections in the code and the test to match the fixture.

- [ ] **Step 4: Run the test**

Run: `~/.cargo/bin/cargo test -p gu-pads dolphin`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-pads
git commit -m "feat(pads): Dolphin adapter"
```

---

### Task 9: Adapters Eden, Azahar, xemu

**Files:**
- Modify: `crates/gu-pads/src/adapters/eden.rs`, `azahar.rs`, `xemu.rs`

- [ ] **Step 1: Failing tests**

`eden.rs`:

```rust
//! Eden: `player_<N>_<key>=` lines of qt-config.ini from the verified template; GUID of the
//! XInput pass without CRC; ports numbered per GUID (identical pads: 0, 1, 2…).

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/eden-player.txt");

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::super::{intents as all, PadCtx};
    use crate::model::Hotkeys;

    #[test]
    fn two_identical_pads_get_ports_0_and_1() {
        let (d, det) = install("eden.exe", &["user"], &[("user/config/qt-config.ini", "eden/qt-config.ini")]);
        let p = players(vec![xbox(0), xbox(1)]);
        let i = all(&PadCtx { players: &p, hotkeys: &Hotkeys::default(), system: "switch", det: &det });
        let text = applied(&det, &i, &d.path().join("user/config/qt-config.ini"));
        assert!(text.contains("guid:030000005e0400008e02000014017801,port:0"));
        assert!(text.contains("player_1_connected=true"));
        assert!(text.contains("player_1_connected\\default=false"));
        assert!(text.contains("guid:030000005e0400008e02000014017801,port:1"));
    }
}
```

`azahar.rs` test: with a `pro(0)` player, every `guid:` of `[Controls]` equals the Pro Controller's `guid_raw`. `xemu.rs` test: `[input.bindings] port1 = '<guid_raw>'` and `[input] gamepad_id`? — check the fixture: ref-configs replaces both `gamepad_id = '…'` and `port1 = '…'`; write both keys at the paths found in the fixture.

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-pads eden azahar xemu`
Expected: FAIL.

- [ ] **Step 3: Implement Eden**

```rust
/// Port of each player: rank among the players with the same GUID.
fn ports(ctx: &PadCtx) -> Vec<u32> {
    ctx.players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            ctx.players[..i]
                .iter()
                .filter(|o| o.pad.guid_xinput == p.pad.guid_xinput)
                .count() as u32
        })
        .collect()
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let mut out = Vec::new();
    for (p, port) in ctx.players.iter().zip(ports(ctx)) {
        let n = p.n - 1;
        let guid = crate::model::no_crc(&p.pad.guid_xinput);
        let why = format!("joueur {} : {}", p.n, p.pad.name);
        let motion = if p.pad.sensors {
            format!("\"engine:sdl,motion:0,port:{port},guid:{guid}\"")
        } else {
            "[empty]".to_string()
        };
        for line in TEMPLATE.lines().filter(|l| !l.trim().is_empty()) {
            let line = line
                .replace("{N}", &n.to_string())
                .replace("{GUID_NOCRC}", &guid)
                .replace("{PORT}", &port.to_string())
                .replace("{MOTION}", &motion);
            let Some((k, v)) = line.split_once('=') else { continue };
            out.push(Intent::new("main", KeyPath::new(&["Controls", k]), Value::str(v), Domain::Pads, why.clone()));
        }
        for (k, v) in [(format!("player_{n}_connected\\default"), "false"), (format!("player_{n}_connected"), "true"), (format!("player_{n}_type\\default"), "false"), (format!("player_{n}_type"), "0")] {
            out.push(Intent::new("main", KeyPath::new(&["Controls", k.as_str()]), Value::str(v), Domain::Pads, why.clone()));
        }
    }
    out
}
```

In the template, the motion lines must read `player_{N}_motionleft={MOTION}` and `player_{N}_motionright={MOTION}` (edit `templates/eden-player.txt` accordingly). `player_N_type` 0 = Pro Controller in Eden: check the value in the fixture for player 0 and use the same. Qt values with `\default=true` are ignored by Eden: every key of the template must also get its `\default=false` line: add, in the loop, an intent `<k>\default = false` for each template key.

- [ ] **Step 4: Implement Azahar and xemu**

`azahar.rs`:

```rust
//! Azahar: the `[Controls]` lines of the verified template, every `guid:` set to player 1's
//! pad (Azahar has one player).

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/azahar-controls.txt");

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    let p = &ctx.players[0];
    let why = format!("joueur 1 : {}", p.pad.name);
    let mut out = Vec::new();
    for line in TEMPLATE.lines().filter(|l| !l.trim().is_empty()) {
        let line = line.replace("{GUID}", &p.pad.guid_raw);
        let Some((k, v)) = line.split_once('=') else { continue };
        out.push(Intent::new("main", KeyPath::new(&["Controls", k]), Value::str(v), Domain::Pads, why.clone()));
        if !k.ends_with("\\default") {
            out.push(Intent::new("main", KeyPath::new(&["Controls", &format!("{k}\\default")]), Value::str("false"), Domain::Pads, why.clone()));
        }
    }
    out
}
```

`xemu.rs`:

```rust
//! xemu: pad of player 1 by its RawInput GUID (`xemu.toml`).

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    ctx.players
        .iter()
        .map(|p| {
            Intent::new(
                "main",
                KeyPath::new(&["input", "bindings", &format!("port{}", p.n)]),
                Value::Str(p.pad.guid_raw.clone()),
                Domain::Pads,
                format!("joueur {} : {}", p.n, p.pad.name),
            )
        })
        .chain(std::iter::once(Intent::new(
            "main",
            KeyPath::new(&["input", "gamepad_id"]),
            Value::Str(ctx.players[0].pad.guid_raw.clone()),
            Domain::Pads,
            "manette principale",
        )))
        .collect()
}
```

Check the exact TOML path of `gamepad_id` in the fixture and fix it.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-pads`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-pads
git commit -m "feat(pads): Eden, Azahar and xemu adapters"
```

---

### Task 10: Adapters RPCS3, Cemu, Ryujinx

**Files:**
- Modify: `crates/gu-pads/src/adapters/rpcs3.rs`, `cemu.rs`, `ryujinx.rs`

- [ ] **Step 1: Failing tests**

`rpcs3.rs` test: with `xbox(0)`, `Default.yml` has `Player 1 Input:` → `Handler: SDL`, `Device: XInput Controller 1`; with `pro(0)`, `Device: Nintendo Switch Pro Controller 1`. `cemu.rs` test: `controller0.xml` (role `controller0`) equals the template with `{INDEX}_{GUID}` = `0_<guid_raw>`, `{NAME}`, `{MOTION}` = `1` for the Pro Controller, `0` for the Xbox pad. `ryujinx.rs` test: `Config.json` → `input_config[0].id == "0-<GUID as .NET Guid>"` computed by `dotnet_guid`.

```rust
    #[test]
    fn dotnet_guid_is_little_endian_for_the_first_three_groups() {
        assert_eq!(super::dotnet_guid("030000005e0400008e02000000007200"), "00000003-045e-0000-8e02-000000007200");
    }
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-pads rpcs3 cemu ryujinx`
Expected: FAIL.

- [ ] **Step 3: Implement RPCS3**

```rust
//! RPCS3: `Player N Input` blocks of `input_configs/global/Default.yml`. Its SDL 3 names any
//! Microsoft pad through XInput "XInput Controller"; devices of the same name are numbered.

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

fn device_name(p: &crate::model::Player, ctx: &PadCtx) -> String {
    let base = if p.pad.vendor == 0x045e { "XInput Controller".to_string() } else { p.pad.name.clone() };
    let rank = ctx.players[..(p.n as usize - 1)]
        .iter()
        .filter(|o| (if o.pad.vendor == 0x045e { "XInput Controller" } else { o.pad.name.as_str() }) == base)
        .count()
        + 1;
    format!("{base} {rank}")
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    ctx.players
        .iter()
        .flat_map(|p| {
            let block = format!("Player {} Input", p.n);
            let why = format!("joueur {} : {}", p.n, p.pad.name);
            [
                Intent::new("input", KeyPath::new(&[block.as_str(), "Handler"]), Value::str("SDL"), Domain::Pads, why.clone()),
                Intent::new("input", KeyPath::new(&[block.as_str(), "Device"]), Value::Str(device_name(p, ctx)), Domain::Pads, why),
            ]
        })
        .collect()
}
```

The YAML editor of E0 never adds a parent: `Player 2 Input:` must exist in the file. RPCS3 writes all seven players' blocks in `Default.yml` once configured; if a block is missing, the error is reported and player 1 still works. Mapping keys of the block (`Config:` children) stay as RPCS3 wrote them (verified template applied once by hand at Wabfall's: SDL default mapping).

- [ ] **Step 4: Implement Cemu and Ryujinx**

`cemu.rs`:

```rust
//! Cemu: one whole controller profile per player (`controllerProfiles/controller<N-1>.xml`),
//! from the verified template; uuid `<index>_<GUID with CRC>`.

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/cemu-sdl.xml");
const ROLES: [&str; 4] = ["controller0", "controller1", "controller2", "controller3"];

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    ctx.players
        .iter()
        .map(|p| {
            let text = TEMPLATE
                .replace("{INDEX}", &p.pad.index.to_string())
                .replace("{GUID}", &p.pad.guid_raw)
                .replace("{NAME}", &p.pad.name)
                .replace("{MOTION}", if p.pad.sensors { "1" } else { "0" });
            Intent::new(ROLES[p.n as usize - 1], KeyPath::whole(), Value::Str(text), Domain::Pads, format!("joueur {} : {}", p.n, p.pad.name))
        })
        .collect()
}
```

Player 1 of the Wii U is the GamePad (`<type>Wii U GamePad</type>` in the template); players 2–4 should be Pro Controllers: make a second template `templates/cemu-sdl-pro.xml` (same file, `<type>Wii U Pro Controller</type>`) and use it for `p.n > 1`.

`ryujinx.rs`:

```rust
//! Ryujinx: `input_config` of Config.json, player entries from the verified template; id
//! `<index>-<SDL GUID as a .NET Guid>` (SDL2GamepadDriver.GenerateGamepadId).

use super::PadCtx;
use gu_emu::{Domain, Intent, KeyPath, Value};

const TEMPLATE: &str = include_str!("../../templates/ryujinx-pad.json");

/// .NET's Guid text of 16 bytes given as 32 hex characters: the first three groups little-endian.
pub fn dotnet_guid(hex: &str) -> String {
    let b: Vec<&str> = (0..16).map(|i| &hex[i * 2..i * 2 + 2]).collect();
    format!(
        "{}{}{}{}-{}{}-{}{}-{}{}-{}{}{}{}{}{}",
        b[3], b[2], b[1], b[0], b[5], b[4], b[7], b[6], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    // Each scalar of each player entry is set by its path (`input_config › <i> › …`).
    let mut out = Vec::new();
    for (i, p) in ctx.players.iter().enumerate() {
        let mut same = 0;
        for o in &ctx.players[..i] {
            if o.pad.guid_raw == p.pad.guid_raw {
                same += 1;
            }
        }
        let id = format!("{same}-{}", dotnet_guid(&p.pad.guid_raw));
        let entry: serde_json::Value = serde_json::from_str(&TEMPLATE.replace("{RYU_ID}", &id).replace("{N}", &p.n.to_string())).expect("template is JSON");
        flatten(&entry, &mut vec!["input_config".into(), i.to_string()], &mut |path, v| {
            out.push(Intent::new("main", gu_emu::KeyPath(path.to_vec()), v, Domain::Pads, format!("joueur {} : {}", p.n, p.pad.name)));
        });
    }
    out
}

fn flatten(v: &serde_json::Value, path: &mut Vec<String>, f: &mut dyn FnMut(&[String], Value)) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                path.push(k.clone());
                flatten(x, path, f);
                path.pop();
            }
        }
        serde_json::Value::String(s) => f(path, Value::Str(s.clone())),
        serde_json::Value::Bool(b) => f(path, Value::Bool(*b)),
        serde_json::Value::Number(n) => f(path, n.as_i64().map(Value::Int).unwrap_or(Value::Float(n.as_f64().unwrap_or(0.0)))),
        _ => {}
    }
}
```

The JSON editor of E0 walks objects only: `input_config` is an array. Extend `gu-emu/src/json.rs` so a path part that parses as a number indexes an array (`get`: `j.get(idx)`; `set`: `as_array_mut()`, pushing `{}` objects up to the index). Add a test there:

```rust
    #[test]
    fn numeric_parts_index_arrays() {
        let mut j = Json::parse("{\"a\": [{\"b\": 1}]}").unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a", "0", "b"])), Some(Value::Int(1)));
        j.set(&KeyPath::new(&["a", "1", "b"]), &Value::Int(2)).unwrap();
        assert_eq!(j.get(&KeyPath::new(&["a", "1", "b"])), Some(Value::Int(2)));
    }
```


- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu -p gu-pads`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-emu crates/gu-pads
git commit -m "feat(pads): RPCS3, Cemu and Ryujinx adapters; JSON arrays by index"
```

---

### Task 10b: No quit confirmation

GameUnite's exit combo (Select + Start twice) closes the emulator with `WM_CLOSE` and kills it after a delay: a "Do you really want to quit?" window would be killed open. Values verified in `ref-configs/pc/emulateurs/*.ini`.

**Files:**
- Modify: `crates/gu-pads/src/adapters/mod.rs`

- [ ] **Step 1: Failing test**

```rust
    #[test]
    fn quit_confirmations_are_turned_off() {
        let get = |id: &str| no_quit_confirmation(id).into_iter().map(|i| (i.key.joined(), i.value.text().unwrap_or_default())).collect::<Vec<_>>();
        assert_eq!(get("pcsx2"), vec![("UI › ConfirmShutdown".to_string(), "false".to_string())]);
        assert_eq!(get("dolphin"), vec![("Interface › ConfirmStop".to_string(), "False".to_string())]);
        assert_eq!(get("eden"), vec![("UI › confirmStop".to_string(), "2".to_string()), ("UI › confirmStop\\default".to_string(), "false".to_string())]);
        assert_eq!(get("azahar"), vec![("UI › confirmClose".to_string(), "false".to_string()), ("UI › confirmClose\\default".to_string(), "false".to_string())]);
        assert!(get("retroarch").is_empty(), "RetroArch handles its own exit");
    }
```

- [ ] **Step 2: Run it to see it fail**

Run: `~/.cargo/bin/cargo test -p gu-pads quit_confirmations`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

```rust
/// Settings that remove the emulator's quit confirmation (spec emulation §6.3).
pub fn no_quit_confirmation(id: &str) -> Vec<Intent> {
    use gu_emu::{Domain, KeyPath, Value};
    let i = |sec: &str, k: &str, v: &str| Intent::new("main", KeyPath::new(&[sec, k]), Value::str(v), Domain::Pads, "pas de confirmation à la fermeture");
    match id {
        "pcsx2" => vec![i("UI", "ConfirmShutdown", "false")],
        "duckstation" => vec![i("Main", "ConfirmPowerOff", "false")],
        "dolphin" => vec![i("Interface", "ConfirmStop", "False")],
        "eden" => vec![i("UI", "confirmStop", "2"), i("UI", "confirmStop\\default", "false")],
        "azahar" => vec![i("UI", "confirmClose", "false"), i("UI", "confirmClose\\default", "false")],
        _ => Vec::new(),
    }
}
```

Check the section of Azahar's `confirmClose` in the `qt-config.ini` fixture (`[UI]`?) and DuckStation's key name in its fixture. In `intents()`, append `no_quit_confirmation(ctx.det.def.id)` to the adapter's intents (only when players are present, like the rest).

- [ ] **Step 4: Run the tests and commit**

Run: `~/.cargo/bin/cargo test -p gu-pads`
Expected: PASS.

```bash
git add crates/gu-pads
git commit -m "feat(pads): no quit confirmation in the managed emulators"
```

---

### Task 11: `PadsSource`, settings, `--pads`

**Files:**
- Create: `crates/gu-app/src/pads.rs`
- Modify: `crates/gu-app/src/prepare.rs` (`sources`), `crates/gu-app/src/settings.rs`, `crates/gu-app/src/cli.rs`, `crates/gu-app/Cargo.toml` (`gu-pads.workspace = true`), `crates/gu-app/src/lib.rs`

- [ ] **Step 1: Settings**

In `InputSettings` (settings.rs) add:

```rust
    /// Common shortcuts written in the emulators (spec emulation §6.3).
    pub game_hotkeys: gu_pads::Hotkeys,
```

(`Default` gives `Hotkeys::default()`.)

- [ ] **Step 2: Failing test**

`crates/gu-app/src/pads.rs`:

```rust
//! The pads domain before a launch: pads seen now, player order, adapters.

use crate::prepare::{IntentSource, PrepareCtx};
use gu_emu::{Domain, Intent};
use gu_pads::adapters::{intents, PadCtx};
use gu_pads::players::{assign, load};
use gu_pads::sdl::PadSource;
use std::path::PathBuf;
use std::sync::Arc;

pub struct PadsSource {
    pub pads: Arc<dyn PadSource>,
    pub players_file: PathBuf,
    pub hotkeys: gu_pads::Hotkeys,
}

impl IntentSource for PadsSource {
    fn domain(&self) -> Domain {
        Domain::Pads
    }

    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
        let players = assign(&self.pads.pads(), &load(&self.players_file));
        Ok(intents(&PadCtx {
            players: &players,
            hotkeys: &self.hotkeys,
            system: ctx.system,
            det: ctx.emulator,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoPads;
    impl PadSource for NoPads {
        fn pads(&self) -> Vec<gu_pads::Pad> {
            Vec::new()
        }
    }

    #[test]
    fn no_pad_no_intent() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("pcsx2-qt.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(t.path().join("portable.ini"), b"").unwrap();
        let det = gu_emu::detect(&exe, &gu_emu::RealDirs).unwrap();
        let s = PadsSource { pads: Arc::new(NoPads), players_file: t.path().join("p.json"), hotkeys: Default::default() };
        let ctx = PrepareCtx { emulator: &det, system: "ps2", game_path: std::path::Path::new("g"), game_id: 1 };
        assert!(s.intents(&ctx).unwrap().is_empty());
    }
}
```

- [ ] **Step 3: Run it, then wire it**

Run: `~/.cargo/bin/cargo test -p gu-app pads`
Expected: PASS once the module compiles.

In `prepare.rs::sources`:

```rust
pub fn sources(settings: &crate::settings::Settings, paths: &AppPaths) -> Vec<Arc<dyn IntentSource>> {
    vec![Arc::new(crate::pads::PadsSource {
        pads: Arc::new(gu_pads::sdl::Sdl3::locate()),
        players_file: paths.emulators_config_dir().join("players.json"),
        hotkeys: settings.input.game_hotkeys.clone(),
    })]
}
```

CLI `--pads`: prints `assign(Sdl3::locate().pads(), load(players.json))` as `P<n>  <name>  raw=<guid_raw> xinput=<guid_xinput> index=<i> slot=<s> sensors=<b>`.

- [ ] **Step 4: Ask once for emulators already present**

A domain is off for an emulator not installed by GameUnite (E0). When `Preparer::run` meets an emulator whose `Managed.asked` is false, it returns a flag in the report (`ask: Some(id)`; add the field to `gu_emu::Report` as `pub ask: Option<String>`, set in `Preparer::run`), and `play::start` adds a toast « GameUnite peut régler les manettes de <Nom> : Réglages › Émulateurs » the first time; `asked` is then set to true. The user turns the domains on in the emulator's sheet (E1 Task 14) — without E1, the same switches are in Réglages › Commandes › Joueurs (Task 12).

- [ ] **Step 5: Run all tests**

Run: `~/.cargo/bin/cargo test --workspace`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add -A crates
git commit -m "feat(app): pads domain before each launch; --pads"
```

---

### Task 12: UI — Commandes › Joueurs

**Files:**
- Create: `ui/src/views/Players.svelte`, `ui/src/lib/players.ts` (+ test)
- Modify: `src-tauri/src/commands.rs` (`pads`, `set_player_one`, `game_hotkeys_memo`), `ui/src/lib/api.ts`, `ui/src/lib/settings/sections.ts` (controls section), `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`, i18n

- [ ] **Step 1: Commands**

```rust
#[tauri::command]
pub fn pads(app: AppHandle) -> Vec<gu_pads::Player> {
    app.state::<AppState>().players()
}

#[tauri::command]
pub fn set_player_one(app: AppHandle, key: String) -> CmdResult<Vec<gu_pads::Player>> {
    app.state::<AppState>().set_player_one(&key).map_err(err)
}
```

`AppState::players()` = `assign(Sdl3::locate().pads(), load(players.json))`; `set_player_one` saves `make_first(load(..), key)` and returns `players()`. Never called during a game (the screen is not reachable then).

- [ ] **Step 2: Failing test of the memo**

`ui/src/lib/players.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { memoLines } from "./players";

describe("hotkeys memo", () => {
  it("lists the shortcuts with the modifier", () => {
    const lines = memoLines({ modifier: "back", menu: "north", save: "rb", load: "lb", slotPrev: "left", slotNext: "right", fastForward: "rt", rewind: "lt", pause: "west", screenshot: "east" }, (b) => b.toUpperCase());
    expect(lines[0]).toBe("BACK + RB · Sauvegarder");
    expect(lines).toHaveLength(9);
  });
});
```

- [ ] **Step 3: Implement**

`ui/src/lib/players.ts`:

```ts
import type { Btn } from "./bindings/Btn";
import type { Hotkeys } from "./bindings/Hotkeys";
import { t } from "./i18n";

const ORDER: [keyof Hotkeys, string][] = [
  ["save", "players.hk.save"], ["load", "players.hk.load"], ["slotPrev", "players.hk.slot_prev"], ["slotNext", "players.hk.slot_next"],
  ["fastForward", "players.hk.ff"], ["rewind", "players.hk.rewind"], ["pause", "players.hk.pause"], ["screenshot", "players.hk.screenshot"], ["menu", "players.hk.menu"],
];

export function memoLines(h: Hotkeys, label: (b: Btn) => string): string[] {
  return ORDER.map(([k, key]) => `${label(h.modifier)} + ${label(h[k] as Btn)} · ${t(key)}`);
}
```

(`gu_pads::Btn` must be exported to TS under a name that does not clash with `gu_input`'s `Btn` binding: rename the TS export with `#[ts(rename = "PadBtn")]` on `gu_pads::model::Btn` and use `PadBtn` here.)

`Players.svelte`: list of `api.pads()` (« Joueur 1 · Xbox 360 Controller », glyph of the pad kind, « gyroscope » when `sensors`); A on a line → `api.setPlayerOne(key)`; then the memo lines (`memoLines(settings.input.gameHotkeys, buttonLabel)`); a « Rafraîchir » action (pads are read on demand). Add the action line « Joueurs et raccourcis des jeux » to the controls section in `sections.ts`, opening page `{ kind: "players" }`.

Strings (`fr.json`):

```json
  "players.title": "Joueurs",
  "players.player": "Joueur {n}",
  "players.make_first": "Devenir joueur 1",
  "players.gyro": "gyroscope",
  "players.none": "Aucune manette vue par SDL",
  "players.hk.save": "Sauvegarder",
  "players.hk.load": "Charger",
  "players.hk.slot_prev": "Emplacement précédent",
  "players.hk.slot_next": "Emplacement suivant",
  "players.hk.ff": "Avance rapide (maintenir)",
  "players.hk.rewind": "Rembobiner (maintenir)",
  "players.hk.pause": "Pause",
  "players.hk.screenshot": "Capture",
  "players.hk.menu": "Menu de l'émulateur",
  "set.controls.players": "Joueurs et raccourcis des jeux"
```

- [ ] **Step 4: Run the UI tests**

Run: `npx vitest run && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add -A ui src-tauri crates
git commit -m "feat(ui): players screen and hotkeys memo"
```

---

### Task 13: Manual checks, decisions

**Files:**
- Create: `docs/manual-tests/emulation-e2.md`
- Modify: spec (decisions)

- [ ] **Step 1: Manual checks**

```markdown
# Vérifications manuelles — émulation E2 (manettes)

Avant : désactiver `pc/manette-bascule.py --surveille` (tâche ou session) pour qu'il n'écrive pas en même temps.
Pour chaque manette — Xbox, PS4, Switch Pro, manette Moonlight (Apollo, depuis le Mac et le téléphone) :
- [ ] `--pads` : nom, GUID et index cohérents avec ceux des fichiers vérifiés de ref-configs.
- [ ] Un jeu par émulateur géré (RetroArch, PCSX2, Dolphin GC et Wii, Azahar, Eden, Cemu, RPCS3, xemu) : la manette répond sans réglage.
- [ ] Pro Controller sur GameCube : A = A (étiquette) ; Xbox : A GameCube = bouton du bas.
- [ ] Gyroscope : Pro Controller dans Eden (visée), Cemu, pointeur Wiimote de Dolphin.
- [ ] Raccourcis : Select + RB sauve, Select + LB charge, Select + RT avance rapide dans RetroArch, PCSX2, Dolphin.
- [ ] Deux manettes : joueurs 1 et 2 dans Dolphin, PCSX2, RetroArch, Eden (deux pads Moonlight identiques : ports 0 et 1).
- [ ] « Devenir joueur 1 » change l'ordre au lancement suivant.
- [ ] Rendre la main (Pads) sur chaque émulateur : fichiers d'avant.
```

- [ ] **Step 2: Decisions**

Append to the spec:

```markdown
## 17. Décisions prises pendant E2

- `Value::Many` pour les clés INI répétées (raccourcis PCSX2 et DuckStation : manette et clavier).
- Adaptateurs écrits à partir des configurations vérifiées de ref-configs (gabarits dans `crates/gu-pads/templates/`), testés sur des copies de ces fichiers.
- Eden : GUID de la passe XInput sans CRC ; xemu, Azahar, Cemu, Ryujinx : GUID de la passe RawInput ; PCSX2, DuckStation, RetroArch : index SDL ; Dolphin : `XInput/<emplacement>` pour une manette XInput, sinon `SDL/0/<nom>` ; RPCS3 : nom (« XInput Controller » pour Microsoft) + rang.
- Les profils Wiimote par jeu (Nunchuk, Horizontale, MotionPlus) restent dans ref-configs.
```

- [ ] **Step 3: Full checks**

Run: `~/.cargo/bin/cargo fmt --all && ~/.cargo/bin/cargo clippy --workspace --all-targets -- -D warnings && ~/.cargo/bin/cargo test --workspace && npx vitest run && npm run check`
Expected: all green.

- [ ] **Step 4: Commit**

```bash
git add -A
git commit -m "docs(emulation): E2 decisions and manual checks"
```
