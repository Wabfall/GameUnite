# Émulation E3 — qualité graphique : implementation plan

> **Status:** done, merged into `main` in November 2026. The checkboxes below were not ticked as the work went: they are not open work.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Each emulator gets the best settings for this PC, this screen (or this Moonlight stream) and this game, without the player choosing anything; the player can only say "smoother" or "prettier" for a game, and turn on a 60 fps patch when the emulator's own base has one.

**Architecture:** New crate `gu-quality`: hardware probe (DXGI, display) behind a trait, tier, display target (with a temporary override written by `--display`), internal-resolution maths, one preset module per emulator producing `gu-emu` intents, per-game enhancements read from the emulators' own bases (PCSX2 switches, Dolphin `Sys/GameSettings`, RPCS3 `patch.yml`). A `QualitySource` (`IntentSource`) runs it before each launch; per-game choices live in the library (migration `0006_quality.sql`). Spec: `docs/superpowers/specs/2026-11-12-emulation-unifiee-design.md` §7.

**Tech Stack:** Rust (`windows` crate: DXGI, GDI), Svelte 5.

**Prerequisite:** E0 merged (E1, E2 not required). Branch `emulation-e3` from `main`.

**Conventions:** as in E0. Reference values: `ref-configs/pc/emulateurs/*.ini`, `ref-configs/pc/dolphin/GFX.ini`, `ref-configs/pc/mode-jeu.py` (`ECHELLES`) — verified on Wabfall's RTX 5070 at 3440×1440 and in 1080p streaming. The E3 criterion compares GameUnite's output with them.

---

## File structure

```
crates/gu-quality/
  Cargo.toml
  src/lib.rs
  src/hardware.rs          Gpu, Display, HardwareProbe, DxgiProbe (Windows)
  src/target.rs            display target: probe or override file (display-target.json)
  src/tier.rs              Tier, from Gpu, bias, forced level
  src/scale.rs             native heights, factor, caps per emulator
  src/presets/mod.rs       QualityCtx, intents() dispatch
  src/presets/pcsx2.rs     src/presets/duckstation.rs  src/presets/dolphin.rs
  src/presets/azahar.rs    src/presets/eden.rs         src/presets/cemu.rs
  src/presets/rpcs3.rs     src/presets/xemu.rs         src/presets/xenia.rs
  src/presets/ppsspp.rs    src/presets/retroarch.rs
  src/games/mod.rs         per-game enhancements (widescreen, 60 fps)
  src/games/dolphin.rs     game id (DolphinTool), Sys/GameSettings codes
  src/games/rpcs3.rs       PARAM.SFO, patch.yml, patch_config.yml
  src/games/names.rs       which patch names are widescreen / 60 fps / excluded
  tests/fixtures/…         real config files and small bases
crates/gu-library/migrations/0006_quality.sql   NEW
crates/gu-library/src/user.rs                   MODIFY: quality prefs of a game
crates/gu-app/src/quality.rs                    NEW  QualitySource, display override
crates/gu-app/src/settings.rs                   MODIFY: QualitySettings
crates/gu-app/src/cli.rs                        MODIFY: --display, --quality
src-tauri/…                                     commands quality_info, game_quality, set_game_quality
ui/src/lib/settings/sections.ts                 MODIFY: section "quality"
ui/src/lib/quickmenu.ts                         MODIFY: Qualité / Écran large / 60 fps
docs/manual-tests/emulation-e3.md              NEW
```

---

### Task 1: Hardware probe

**Files:**
- Create: `crates/gu-quality/Cargo.toml`, `src/lib.rs`, `src/hardware.rs`
- Modify: workspace `Cargo.toml` (`gu-quality` path; add `"Win32_Graphics_Dxgi"`, `"Win32_Graphics_Dxgi_Common"`, `"Win32_Graphics_Gdi"` to the `windows` features)

- [ ] **Step 1: Crate**

```toml
[package]
name = "gu-quality"
version.workspace = true
edition.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
gu-emu.workspace = true
gu-http.workspace = true
regex.workspace = true
serde.workspace = true
serde_json.workspace = true
sha2.workspace = true
ts-rs.workspace = true

[target.'cfg(windows)'.dependencies]
windows.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

`src/lib.rs`:

```rust
//! Graphics quality for the emulators (spec emulation §7): what the PC and the screen can do,
//! the internal resolution that follows, and the settings each emulator gets.

pub mod games;
pub mod hardware;
pub mod presets;
pub mod scale;
pub mod target;
pub mod tier;

pub use hardware::{Display, Gpu, GpuVendor, HardwareProbe};
pub use tier::Tier;
```

- [ ] **Step 2: Types and the Windows probe**

`src/hardware.rs`:

```rust
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

impl GpuVendor {
    pub fn from_pci(id: u32) -> Self {
        match id {
            0x10de => GpuVendor::Nvidia,
            0x1002 | 0x1022 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            _ => GpuVendor::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Gpu {
    pub name: String,
    pub vendor: GpuVendor,
    /// Dedicated video memory, MiB (0 for most integrated GPUs).
    pub vram_mb: u32,
    /// No dedicated memory, or an Intel/AMD APU.
    pub integrated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Display {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}

pub trait HardwareProbe: Send + Sync {
    fn gpu(&self) -> Option<Gpu>;
    fn display(&self) -> Option<Display>;
}

#[cfg(windows)]
pub struct DxgiProbe;

#[cfg(windows)]
impl HardwareProbe for DxgiProbe {
    fn gpu(&self) -> Option<Gpu> {
        use windows::Win32::Graphics::Dxgi::*;
        // SAFETY: plain DXGI calls; the adapter description is a fixed-size struct.
        unsafe {
            let f: IDXGIFactory6 = CreateDXGIFactory1().ok()?;
            let a: IDXGIAdapter1 = f
                .EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
                .ok()?;
            let d = a.GetDesc1().ok()?;
            if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                return None;
            }
            let end = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
            let vram_mb = (d.DedicatedVideoMemory / (1024 * 1024)) as u32;
            let vendor = GpuVendor::from_pci(d.VendorId);
            Some(Gpu {
                name: String::from_utf16_lossy(&d.Description[..end]),
                vendor,
                vram_mb,
                integrated: vram_mb < 512 || vendor == GpuVendor::Intel && vram_mb < 4096,
            })
        }
    }

    fn display(&self) -> Option<Display> {
        use windows::Win32::Graphics::Gdi::*;
        // SAFETY: EnumDisplaySettingsW fills a DEVMODEW whose size is set first.
        unsafe {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut dm)
                .as_bool()
                .then_some(Display {
                    width: dm.dmPelsWidth,
                    height: dm.dmPelsHeight,
                    hz: dm.dmDisplayFrequency,
                })
        }
    }
}
```

The display read is the primary screen's (GameUnite runs full screen on it). Intel Arc GPUs have dedicated memory ≥ 4 GiB and count as dedicated.

- [ ] **Step 3: Test the vendor table, build, try it**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_by_pci_id() {
        assert_eq!(GpuVendor::from_pci(0x10de), GpuVendor::Nvidia);
        assert_eq!(GpuVendor::from_pci(0x1002), GpuVendor::Amd);
        assert_eq!(GpuVendor::from_pci(0x8086), GpuVendor::Intel);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "prints the real hardware"]
    fn real_probe() {
        println!("{:?} {:?}", DxgiProbe.gpu(), DxgiProbe.display());
    }
}
```

Run: `~/.cargo/bin/cargo test -p gu-quality -- --include-ignored --nocapture real_probe vendors`
Expected: on Wabfall's PC, `NVIDIA GeForce RTX 5070`, ~12 GiB, `3440×1440 @ 144` (adjust the `windows` API calls if signatures differ in the pinned `windows` version).

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml Cargo.lock crates/gu-quality
git commit -m "feat(quality): GPU and display probe"
```

---

### Task 2: Tier and display target

**Files:**
- Modify: `crates/gu-quality/src/tier.rs`, `crates/gu-quality/src/target.rs`

- [ ] **Step 1: Failing tests**

`tier.rs`:

```rust
use crate::hardware::Gpu;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Tier {
    Light,
    Medium,
    High,
    VeryHigh,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::GpuVendor;

    fn gpu(vram_mb: u32, integrated: bool) -> Gpu {
        Gpu { name: "x".into(), vendor: GpuVendor::Nvidia, vram_mb, integrated }
    }

    #[test]
    fn tiers_from_video_memory() {
        assert_eq!(Tier::of(Some(&gpu(0, true))), Tier::Light);
        assert_eq!(Tier::of(Some(&gpu(2048, false))), Tier::Light);
        assert_eq!(Tier::of(Some(&gpu(4096, false))), Tier::Medium);
        assert_eq!(Tier::of(Some(&gpu(8192, false))), Tier::High);
        assert_eq!(Tier::of(Some(&gpu(12227, false))), Tier::VeryHigh);
        assert_eq!(Tier::of(None), Tier::Medium);
    }

    #[test]
    fn bias_moves_one_step_and_stays_in_range() {
        assert_eq!(Tier::High.biased(1), Tier::VeryHigh);
        assert_eq!(Tier::VeryHigh.biased(1), Tier::VeryHigh);
        assert_eq!(Tier::Light.biased(-1), Tier::Light);
        assert_eq!(Tier::Medium.biased(-1), Tier::Light);
    }

    #[test]
    fn supersampling_per_tier() {
        assert_eq!(Tier::VeryHigh.supersampling(), 2.0);
        assert_eq!(Tier::High.supersampling(), 1.5);
        assert_eq!(Tier::Medium.supersampling(), 1.0);
    }
}
```

`target.rs`:

```rust
//! The screen the game will be seen on: the PC's display, or the size a script gave with
//! `--display` (a Moonlight client). Spec emulation §7.1.

use crate::hardware::{Display, HardwareProbe};
use std::path::Path;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        assert_eq!(parse("1920x1080@60"), Some(Display { width: 1920, height: 1080, hz: 60 }));
        assert_eq!(parse("2560x1440"), Some(Display { width: 2560, height: 1440, hz: 60 }));
        assert_eq!(parse("nope"), None);
    }

    #[test]
    fn the_override_wins_and_can_be_cleared() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("display-target.json");
        struct P;
        impl HardwareProbe for P {
            fn gpu(&self) -> Option<crate::Gpu> { None }
            fn display(&self) -> Option<Display> { Some(Display { width: 3440, height: 1440, hz: 144 }) }
        }
        assert_eq!(current(&P, &f).height, 1440);
        set_override(&f, Some(Display { width: 1920, height: 1080, hz: 60 })).unwrap();
        assert_eq!(current(&P, &f).height, 1080);
        set_override(&f, None).unwrap();
        assert_eq!(current(&P, &f).height, 1440);
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality tier target`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

`tier.rs`:

```rust
impl Tier {
    /// Spec emulation §7.2. Unknown GPU: Medium.
    pub fn of(gpu: Option<&Gpu>) -> Self {
        match gpu {
            None => Tier::Medium,
            Some(g) if g.integrated || g.vram_mb < 3 * 1024 => Tier::Light,
            Some(g) if g.vram_mb < 6 * 1024 => Tier::Medium,
            Some(g) if g.vram_mb < 11 * 1024 => Tier::High,
            Some(_) => Tier::VeryHigh,
        }
    }

    const ALL: [Tier; 4] = [Tier::Light, Tier::Medium, Tier::High, Tier::VeryHigh];

    pub fn biased(self, bias: i8) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap() as i32 + bias as i32;
        Self::ALL[i.clamp(0, 3) as usize]
    }

    pub fn supersampling(self) -> f32 {
        match self {
            Tier::Light | Tier::Medium => 1.0,
            Tier::High => 1.5,
            Tier::VeryHigh => 2.0,
        }
    }
}
```

`target.rs`:

```rust
pub fn parse(s: &str) -> Option<Display> {
    let (size, hz) = s.split_once('@').unwrap_or((s, "60"));
    let (w, h) = size.split_once('x')?;
    Some(Display {
        width: w.trim().parse().ok()?,
        height: h.trim().parse().ok()?,
        hz: hz.trim().parse().ok()?,
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    width: u32,
    height: u32,
    hz: u32,
}

pub fn set_override(file: &Path, d: Option<Display>) -> std::io::Result<()> {
    match d {
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
        Some(d) => {
            let text = serde_json::to_string(&Saved { width: d.width, height: d.height, hz: d.hz })
                .map_err(std::io::Error::other)?;
            gu_emu::apply::write_atomic(file, &text)
        }
    }
}

/// The override if set, else the probe, else 1920×1080 at 60 Hz.
pub fn current(probe: &dyn HardwareProbe, file: &Path) -> Display {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<Saved>(&s).ok())
        .map(|s| Display { width: s.width, height: s.height, hz: s.hz })
        .or_else(|| probe.display())
        .unwrap_or(Display { width: 1920, height: 1080, hz: 60 })
}
```

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-quality tier target`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-quality
git commit -m "feat(quality): tiers and display target"
```

---

### Task 3: Internal resolution maths

**Files:**
- Modify: `crates/gu-quality/src/scale.rs`

- [ ] **Step 1: Failing tests**

```rust
//! Internal resolution factor (spec emulation §7.3).

use crate::tier::Tier;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_examples() {
        // 1440 lines, Very high, PS2: 1440 × 2 / 448 = 6.4 → 7, capped at 6.
        assert_eq!(factor("ps2", 1440, Tier::VeryHigh, cap("pcsx2", Tier::VeryHigh)), 6);
        // 1080p stream, High, PS2: 1080 × 1.5 / 448 = 3.6 → 4.
        assert_eq!(factor("ps2", 1080, Tier::High, cap("pcsx2", Tier::High)), 4);
    }

    #[test]
    fn matches_the_verified_save_nas_values() {
        // pc/emulateurs/pcsx2.ini: 6x at 1440 lines; mode-jeu.py: 4x at ≤ 1200 lines.
        assert_eq!(factor("ps2", 1440, Tier::VeryHigh, cap("pcsx2", Tier::VeryHigh)), 6);
        assert_eq!(factor("ps2", 1080, Tier::VeryHigh, cap("pcsx2", Tier::VeryHigh)), 5);
        // Azahar, top screen 1:1 (ceil(h / 240), 5 to 9 in mode-jeu.py): 1440 → 6, 1080 → 5.
        assert_eq!(factor("n3ds", 1440, Tier::Medium, cap("azahar", Tier::VeryHigh)), 6);
        // Dolphin 5x at 1440 lines (GFX.ini of ref-configs): 1440 × 2 / 528 = 5.45 → 6, cap 6; see
        // decisions: the cap for Very high is 5 to match the verified value.
        assert_eq!(factor("gc", 1440, Tier::VeryHigh, cap("dolphin", Tier::VeryHigh)), 5);
    }

    #[test]
    fn never_below_one_and_unknown_systems_are_one() {
        assert_eq!(factor("ps2", 240, Tier::Light, 8), 1);
        assert_eq!(factor("nes", 1440, Tier::VeryHigh, 8), 1);
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality scale`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

```rust
/// Native height of the 3D systems GameUnite scales (ES-DE ids). 2D systems: none.
pub fn native_height(system: &str) -> Option<u32> {
    Some(match system {
        "psx" | "n64" | "n3ds" => 240,
        "nds" => 192,
        "psp" => 272,
        "ps2" => 448,
        "gc" | "wii" => 528,
        "dreamcast" | "naomi" | "atomiswave" | "xbox" => 480,
        "wiiu" | "ps3" | "xbox360" | "switch" | "psvita" => 720,
        _ => return None,
    })
}

/// Highest factor per emulator and tier. Very high values follow Wabfall's verified settings
/// (PCSX2 6x, Dolphin 5x, Eden 3x, Azahar up to 9x).
pub fn cap(emulator: &str, tier: Tier) -> u32 {
    let row: [u32; 4] = match emulator {
        "pcsx2" | "duckstation" | "ppsspp" => [2, 4, 5, 6],
        "dolphin" => [2, 3, 4, 5],
        "azahar" => [3, 5, 7, 9],
        "eden" | "ryujinx" => [1, 1, 2, 3],
        "rpcs3" | "xemu" | "xenia" => [1, 1, 2, 3],
        "retroarch" => [2, 4, 6, 8],
        _ => [1, 1, 1, 1],
    };
    row[tier as usize]
}

/// `ceil(height × supersampling(tier) / native)`, at least 1, at most `cap`.
pub fn factor(system: &str, height: u32, tier: Tier, cap: u32) -> u32 {
    let Some(native) = native_height(system) else {
        return 1;
    };
    let want = (height as f32 * tier.supersampling() / native as f32).ceil() as u32;
    want.clamp(1, cap.max(1))
}
```

Azahar's verified rule is 1:1 for the top screen, whatever the tier (`ceil(h/240)`): its preset (Task 5) calls `factor` with `Tier::Medium` (supersampling 1).

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-quality scale`
Expected: PASS. If an expectation differs, the verified value wins: adjust `cap`, never the test's verified number.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-quality
git commit -m "feat(quality): internal resolution factor"
```

---

### Task 4: Presets — context and PCSX2, DuckStation, PPSSPP

**Files:**
- Create: `crates/gu-quality/src/presets/mod.rs`, `pcsx2.rs`, `duckstation.rs`, `ppsspp.rs`
- Create: `crates/gu-quality/tests/fixtures/{pcsx2/PCSX2.ini,duckstation/settings.ini,ppsspp/ppsspp.ini,…}` (copy as in E2 Task 2 from Wabfall's PC; DuckStation from a fresh install)

- [ ] **Step 1: Context and dispatch**

`src/presets/mod.rs`:

```rust
//! Settings per emulator → intents.

pub mod azahar;
pub mod cemu;
pub mod dolphin;
pub mod duckstation;
pub mod eden;
pub mod pcsx2;
pub mod ppsspp;
pub mod retroarch;
pub mod rpcs3;
pub mod xemu;
pub mod xenia;

use crate::hardware::{Display, GpuVendor};
use crate::tier::Tier;
use gu_emu::{Detected, Domain, Intent, KeyPath, Value};

pub struct QualityCtx<'a> {
    pub det: &'a Detected,
    pub system: &'a str,
    pub display: Display,
    /// Tier after the game's bias.
    pub tier: Tier,
    pub vendor: GpuVendor,
}

impl QualityCtx<'_> {
    pub fn factor(&self) -> u32 {
        crate::scale::factor(self.system, self.display.height, self.tier, crate::scale::cap(self.det.def.id, self.tier))
    }

    /// Vulkan, except Direct3D 12 on an Intel GPU for the emulators that have it.
    pub fn vulkan(&self) -> bool {
        self.vendor != GpuVendor::Intel
    }

    pub fn light(&self) -> bool {
        self.tier == Tier::Light
    }
}

pub fn set(role: &'static str, path: &[&str], v: Value, why: impl Into<String>) -> Intent {
    Intent::new(role, KeyPath::new(path), v, Domain::Quality, why)
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    match ctx.det.def.id {
        "pcsx2" => pcsx2::intents(ctx),
        "duckstation" => duckstation::intents(ctx),
        "ppsspp" => ppsspp::intents(ctx),
        "dolphin" => dolphin::intents(ctx),
        "azahar" => azahar::intents(ctx),
        "eden" => eden::intents(ctx),
        "cemu" => cemu::intents(ctx),
        "rpcs3" => rpcs3::intents(ctx),
        "xemu" => xemu::intents(ctx),
        "xenia" => xenia::intents(ctx),
        "retroarch" => retroarch::intents(ctx),
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod test_util {
    use super::*;
    use gu_emu::{detect, RealDirs};

    pub fn ctx_for<'a>(det: &'a Detected, system: &'a str, height: u32, tier: Tier) -> QualityCtx<'a> {
        QualityCtx { det, system, display: Display { width: height * 21 / 9, height, hz: 144 }, tier, vendor: GpuVendor::Nvidia }
    }

    /// A portable install with no file: intents are checked as values, not as file text.
    pub fn det(exe: &str, markers: &[&str]) -> (tempfile::TempDir, Detected) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(exe), b"").unwrap();
        for m in markers {
            std::fs::write(d.path().join(m), b"").unwrap();
        }
        let det = detect(&d.path().join(exe), &RealDirs).unwrap();
        (d, det)
    }

    pub fn value(intents: &[Intent], path: &[&str]) -> Option<String> {
        intents.iter().find(|i| i.key.0 == path).and_then(|i| i.value.text())
    }
}
```

Each other module starts as `pub fn intents(_: &super::QualityCtx) -> Vec<gu_emu::Intent> { Vec::new() }` until its task.

- [ ] **Step 2: Failing tests**

`src/presets/pcsx2.rs`:

```rust
//! PCSX2 (`inis/PCSX2.ini`): reference `ref-configs/pc/emulateurs/pcsx2.ini`.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det("pcsx2-qt.exe", &["portable.ini"]);
        let i = intents(&ctx_for(&det, "ps2", 1440, Tier::VeryHigh));
        assert_eq!(value(&i, &["EmuCore/GS", "upscale_multiplier"]).as_deref(), Some("6"));
        assert_eq!(value(&i, &["EmuCore/GS", "MaxAnisotropy"]).as_deref(), Some("16"));
        assert_eq!(value(&i, &["EmuCore/GS", "accurate_blending_unit"]).as_deref(), Some("2"));
        assert_eq!(value(&i, &["EmuCore/GS", "VsyncEnable"]).as_deref(), Some("true"));
        assert_eq!(value(&i, &["EmuCore", "EnableWideScreenPatches"]).as_deref(), Some("true"));
        assert_eq!(value(&i, &["EmuCore", "EnableNoInterlacingPatches"]).as_deref(), Some("true"));
    }

    #[test]
    fn light_keeps_it_cheap() {
        let (_d, det) = det("pcsx2-qt.exe", &["portable.ini"]);
        let i = intents(&ctx_for(&det, "ps2", 1080, Tier::Light));
        assert_eq!(value(&i, &["EmuCore/GS", "upscale_multiplier"]).as_deref(), Some("2"));
        assert_eq!(value(&i, &["EmuCore/GS", "MaxAnisotropy"]).as_deref(), Some("0"));
        assert_eq!(value(&i, &["EmuCore/GS", "accurate_blending_unit"]).as_deref(), Some("1"));
    }
}
```

`duckstation.rs` test: PS1 at 1440, Very high → `[GPU] ResolutionScale = 6`, `PGXPEnable = true`, `TrueColor = true`, `[Display] VSync = true`. `ppsspp.rs` test: PSP at 1440, Very high → `[Graphics] InternalResolution = 6` (1440×2/272 = 10.6, cap 6), `AnisotropyLevel = 4`.

- [ ] **Step 3: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality presets`
Expected: FAIL.

- [ ] **Step 4: Implement**

`pcsx2.rs`:

```rust
pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    let why = format!("définition ×{f} pour {} lignes", ctx.display.height);
    let gs = |k: &str, v: Value, w: &str| set("main", &["EmuCore/GS", k], v, w);
    vec![
        gs("upscale_multiplier", Value::Int(f as i64), &why),
        gs("MaxAnisotropy", Value::Int(if ctx.light() { 0 } else { 16 }), "filtrage anisotrope"),
        gs("accurate_blending_unit", Value::Int(if ctx.light() { 1 } else { 2 }), "mélange des couleurs"),
        gs("VsyncEnable", Value::Bool(true), "synchronisation verticale"),
        set("main", &["EmuCore", "EnableWideScreenPatches"], Value::Bool(true), "patchs écran large de PCSX2"),
        set("main", &["EmuCore", "EnableNoInterlacingPatches"], Value::Bool(true), "patchs anti-entrelacement de PCSX2"),
    ]
}
```

`duckstation.rs`:

```rust
//! DuckStation (`settings.ini`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set("main", &["GPU", "ResolutionScale"], Value::Int(f as i64), format!("définition ×{f}")),
        set("main", &["GPU", "Renderer"], Value::str(if ctx.vulkan() { "Vulkan" } else { "D3D12" }), "pilote graphique"),
        set("main", &["GPU", "PGXPEnable"], Value::Bool(!ctx.light()), "géométrie précise"),
        set("main", &["GPU", "TrueColor"], Value::Bool(true), "couleurs 24 bits"),
        set("main", &["Display", "VSync"], Value::Bool(true), "synchronisation verticale"),
    ]
}
```

`ppsspp.rs`:

```rust
//! PPSSPP (`PSP/SYSTEM/ppsspp.ini`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set("main", &["Graphics", "InternalResolution"], Value::Int(f as i64), format!("définition ×{f}")),
        set("main", &["Graphics", "AnisotropyLevel"], Value::Int(if ctx.light() { 0 } else { 4 }), "filtrage anisotrope 16x"),
        set("main", &["Graphics", "VSyncInterval"], Value::Bool(true), "synchronisation verticale"),
    ]
}
```

Check every key and value encoding against the fixtures (DuckStation's renderer names, PPSSPP's `AnisotropyLevel` scale 0–4 and `VSyncInterval` name) and fix code and tests together.

- [ ] **Step 5: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-quality presets`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gu-quality
git commit -m "feat(quality): PCSX2, DuckStation and PPSSPP presets"
```

---

### Task 5: Presets — Dolphin, Azahar, Eden

**Files:**
- Modify: `src/presets/dolphin.rs`, `azahar.rs`, `eden.rs`

- [ ] **Step 1: Failing tests**

Dolphin (reference `ref-configs/pc/dolphin/GFX.ini`): GC at 1440 Very high → role `gfx` `[Settings] InternalResolution = 5`, `[Enhancements] MaxAnisotropy = 4`, `[Settings] ShaderCompilationMode = 2`, role `main` `[Core] GFXBackend = Vulkan`; on Intel → `D3D12`.
Azahar: 3DS at 1440 → `[Renderer] resolution_factor = 6` and `resolution_factor\default = false`, `graphics_api` Vulkan value as in the fixture.
Eden: Switch at 1440 Very high → `[Renderer] resolution_setup = 7` (3x, value verified in ref-configs: 7 = 3x, 6 = 2x), `\default=false`; at 1080 High → 6 (2x).

```rust
    #[test]
    fn eden_values_are_save_nas() {
        let (_d, det) = det("eden.exe", &[]);
        let i = intents(&ctx_for(&det, "switch", 1440, Tier::VeryHigh));
        assert_eq!(value(&i, &["Renderer", "resolution_setup"]).as_deref(), Some("7"));
        assert_eq!(value(&i, &["Renderer", "resolution_setup\\default"]).as_deref(), Some("false"));
        let i = intents(&ctx_for(&det, "switch", 1080, Tier::High));
        assert_eq!(value(&i, &["Renderer", "resolution_setup"]).as_deref(), Some("6"));
    }
```

(Use `det("eden.exe", &[])` and create the `user` folder in the helper first: add a variant `det_dir(exe, dirs)` that creates folders for Qt emulators.)

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality presets`
Expected: FAIL.

- [ ] **Step 3: Implement**

`dolphin.rs`:

```rust
//! Dolphin (`GFX.ini`, `Dolphin.ini`): reference `ref-configs/pc/dolphin/GFX.ini`.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set("gfx", &["Settings", "InternalResolution"], Value::Int(f as i64), format!("définition ×{f}")),
        set("gfx", &["Enhancements", "MaxAnisotropy"], Value::Int(if ctx.light() { 0 } else { 4 }), "filtrage anisotrope 16x"),
        set("gfx", &["Settings", "ShaderCompilationMode"], Value::Int(2), "ubershaders hybrides : pas de saccades"),
        set("gfx", &["Hardware", "VSync"], Value::str("True"), "synchronisation verticale"),
        set("main", &["Core", "GFXBackend"], Value::str(if ctx.vulkan() { "Vulkan" } else { "D3D12" }), "pilote graphique"),
    ]
}
```

`azahar.rs`:

```rust
//! Azahar (`qt-config.ini`): top screen at 1:1 of the target (ref-configs `ECHELLES`).

use super::{set, QualityCtx};
use crate::tier::Tier;
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = crate::scale::factor("n3ds", ctx.display.height, Tier::Medium, crate::scale::cap("azahar", ctx.tier));
    vec![
        set("main", &["Renderer", "resolution_factor"], Value::Int(f as i64), format!("écran du haut à 1 pour 1 (×{f})")),
        set("main", &["Renderer", "resolution_factor\\default"], Value::str("false"), "valeur prise en compte"),
    ]
}
```

`eden.rs`:

```rust
//! Eden (`qt-config.ini`). `resolution_setup`: 6 = 2x, 7 = 3x (verified in ref-configs); check
//! the enum `ResolutionSetup` in Eden's `src/common/settings_enums.h` for 1x.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

fn setup_value(factor: u32) -> i64 {
    match factor {
        0 | 1 => 2,
        2 => 6,
        _ => 7,
    }
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set("main", &["Renderer", "resolution_setup"], Value::Int(setup_value(f)), format!("définition ×{f}")),
        set("main", &["Renderer", "resolution_setup\\default"], Value::str("false"), "valeur prise en compte"),
    ]
}
```

The value for 1x (`2` above) must be checked against Eden's enum and the test extended for it.

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-quality presets`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-quality
git commit -m "feat(quality): Dolphin, Azahar and Eden presets"
```

---

### Task 6: Presets — Cemu, RPCS3, xemu, Xenia, RetroArch

**Files:**
- Modify: `src/presets/cemu.rs`, `rpcs3.rs`, `xemu.rs`, `xenia.rs`, `retroarch.rs`

- [ ] **Step 1: Failing tests**

- Cemu: `["content", "Graphic", "api"] = 1` (Vulkan), `["content", "Graphic", "AsyncCompile"] = true` (paths from the `settings.xml` fixture).
- RPCS3: role `main`: `["Video", "Resolution Scale"] = 300` at 1440 Very high (factor 3 → 300 %), `["Video", "Anisotropic Filter Override"] = 16`, `["Video", "Shader Mode"] = "Async with Shader Interpreter"` (value written in ref-configs, 03/11/2026).
- xemu: `["display", "quality", "surface_scale"] = 3` at 1440 Very high (480 native, cap 3).
- Xenia: `["GPU", "draw_resolution_scale_x"] = 3`, `["GPU", "draw_resolution_scale_y"] = 3`.
- RetroArch: `video_driver = "vulkan"`; for system `psx` the core option `beetle_psx_hw_internal_resolution = "8x"` at 1440 Very high (240 native, cap 8: 1440×2/240 = 12 → 8) in role `core-options` (add `FileDef { role: "core-options", format: Format::RetroArchCfg, rel: &["retroarch-core-options.cfg"] }` to `retroarch` in `gu-emu::known`, and `global_core_options = "true"` in `main`, so one file holds every core's options); `n64` → `mupen64plus-parallel-rdp-upscaling = "8x"` and `mupen64plus-rdp-plugin = "parallel"`.

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality presets`
Expected: FAIL.

- [ ] **Step 3: Implement**

`cemu.rs`:

```rust
//! Cemu (`settings.xml`): resolution comes from graphic packs (out of scope); Vulkan and
//! asynchronous shader compilation.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(_ctx: &QualityCtx) -> Vec<Intent> {
    vec![
        set("main", &["content", "Graphic", "api"], Value::Int(1), "Vulkan"),
        set("main", &["content", "Graphic", "AsyncCompile"], Value::str("true"), "compilation des shaders asynchrone"),
    ]
}
```

`rpcs3.rs`:

```rust
//! RPCS3 (`config/config.yml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set("main", &["Video", "Resolution Scale"], Value::Int(f as i64 * 100), format!("définition {} %", f * 100)),
        set("main", &["Video", "Anisotropic Filter Override"], Value::Int(if ctx.light() { 0 } else { 16 }), "filtrage anisotrope"),
        set("main", &["Video", "Shader Mode"], Value::str("Async with Shader Interpreter"), "moins de saccades au premier passage"),
    ]
}
```

`xemu.rs`:

```rust
//! xemu (`xemu.toml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![set("main", &["display", "quality", "surface_scale"], Value::Int(f as i64), format!("définition ×{f}"))]
}
```

`xenia.rs`:

```rust
//! Xenia Canary (`xenia-canary.config.toml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor() as i64;
    vec![
        set("main", &["GPU", "draw_resolution_scale_x"], Value::Int(f), format!("définition ×{f}")),
        set("main", &["GPU", "draw_resolution_scale_y"], Value::Int(f), format!("définition ×{f}")),
    ]
}
```

`retroarch.rs`:

```rust
//! RetroArch: video driver and the options of the 3D cores (one global options file).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    let mut out = vec![
        set("main", &["video_driver"], Value::str(if ctx.vulkan() { "vulkan" } else { "d3d12" }), "pilote graphique"),
        set("main", &["global_core_options"], Value::str("true"), "options des cœurs dans un seul fichier"),
        set("main", &["video_vsync"], Value::str("true"), "synchronisation verticale"),
    ];
    let opt = |k: &str, v: String| set("core-options", &[k], Value::Str(v), format!("définition ×{f}"));
    match ctx.system {
        "psx" => out.push(opt("beetle_psx_hw_internal_resolution", format!("{f}x"))),
        "n64" => {
            out.push(opt("mupen64plus-rdp-plugin", "parallel".into()));
            out.push(opt("mupen64plus-parallel-rdp-upscaling", format!("{f}x")));
        }
        "dreamcast" | "naomi" | "atomiswave" => {
            out.push(opt("reicast_internal_resolution", format!("{}x{}", 640 * f, 480 * f)));
        }
        "psp" => out.push(opt("ppsspp_internal_resolution", format!("{}x{}", 480 * f, 272 * f))),
        _ => {}
    }
    out
}
```

Valid option values are enumerations in each core (`1x, 2x, 4x, 8x, 16x` for Beetle PSX HW; `2x, 4x, 8x` for ParaLLEl-RDP; Flycast's list of sizes). Round `f` down to the nearest valid value of each core: add per-core lists (from each core's `.opt` fixture after a first launch) and a `nearest(list, f)` helper with tests (`nearest(&[1,2,4,8,16], 6) == 4`). Use the option names found in the fixtures (Flycast may use `flycast_internal_resolution` in recent versions).

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu -p gu-quality`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu crates/gu-quality
git commit -m "feat(quality): Cemu, RPCS3, xemu, Xenia and RetroArch presets"
```

---

### Task 7: Per-game enhancements — patch names and Dolphin codes

**Files:**
- Modify: `crates/gu-quality/src/games/mod.rs`, `names.rs`, `dolphin.rs`

- [ ] **Step 1: Failing tests**

`games/names.rs`:

```rust
//! Which patches are widescreen, which are 60 fps, which are never touched.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Widescreen,
    Fps60,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_names() {
        assert_eq!(kind("16:9 Widescreen"), Some(Kind::Widescreen));
        assert_eq!(kind("Widescreen Hack (21:9)"), Some(Kind::Widescreen));
        assert_eq!(kind("Unlock FPS"), Some(Kind::Fps60));
        assert_eq!(kind("60 FPS"), Some(Kind::Fps60));
        assert_eq!(kind("60fps"), Some(Kind::Fps60));
        assert_eq!(kind("Infinite Health"), None);
        assert_eq!(kind("Widescreen + Infinite ammo"), None, "excluded words win");
        assert_eq!(kind("Disable Bloom"), None);
    }
}
```

`games/dolphin.rs`:

```rust
//! Dolphin's own widescreen and 60 fps codes (`Sys/GameSettings/<id>.ini` of the install),
//! enabled per game in `User/GameSettings/<id>.ini`.

#[cfg(test)]
mod tests {
    use super::*;

    const SYS: &str = "[OnFrame]\n$16:9 Widescreen\n0x80001234:dword:0x3F800000\n$60 FPS\n0x80005678:byte:0x01\n$Moon Jump\n0x1:byte:0x1\n[OnFrame_Enabled]\n";

    #[test]
    fn lists_codes_by_kind() {
        let codes = codes(SYS);
        assert_eq!(codes, vec![("16:9 Widescreen".to_string(), crate::games::names::Kind::Widescreen), ("60 FPS".to_string(), crate::games::names::Kind::Fps60)]);
    }

    #[test]
    fn game_id_from_dolphin_tool_output() {
        assert_eq!(parse_game_id("Internal Name: Super Mario Sunshine\nGame ID: GMSE01\nRevision: 0\n").as_deref(), Some("GMSE01"));
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality games`
Expected: FAIL.

- [ ] **Step 3: Implement**

`names.rs`:

```rust
const EXCLUDED: &[&str] = &["infinite", "cheat", "debug", "moon jump", "max ", "all items", "unlock all", "money", "ammo", "health", "invincib"];

pub fn kind(name: &str) -> Option<Kind> {
    let n = name.to_lowercase();
    if EXCLUDED.iter().any(|x| n.contains(x)) {
        return None;
    }
    if n.contains("widescreen") || n.contains("16:9") || n.contains("21:9") || n.contains("ultrawide") {
        return Some(Kind::Widescreen);
    }
    let fps = regex::Regex::new(r"(unlock(ed)? ?fps|\b60 ?fps\b|\b60 ?hz\b)").expect("regex");
    fps.is_match(&n).then_some(Kind::Fps60)
}
```

`dolphin.rs`:

```rust
use crate::games::names::{kind, Kind};
use std::path::Path;

/// `(name, kind)` of the widescreen and 60 fps codes of a `Sys/GameSettings/<id>.ini`.
pub fn codes(sys_ini: &str) -> Vec<(String, Kind)> {
    let mut in_frame = false;
    let mut out = Vec::new();
    for l in sys_ini.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            in_frame = t == "[OnFrame]";
            continue;
        }
        if in_frame {
            if let Some(name) = t.strip_prefix('$') {
                if let Some(k) = kind(name) {
                    out.push((name.to_string(), k));
                }
            }
        }
    }
    out
}

pub fn parse_game_id(out: &str) -> Option<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("Game ID:"))
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() == 6)
}

/// Game id of a disc by `DolphinTool.exe header -i <file>` (next to Dolphin), cached by the
/// caller.
pub fn game_id(dolphin_exe: &Path, game: &Path) -> Option<String> {
    let tool = dolphin_exe.with_file_name("DolphinTool.exe");
    let out = std::process::Command::new(tool)
        .args(["header", "-i"])
        .arg(game)
        .output()
        .ok()?;
    parse_game_id(&String::from_utf8_lossy(&out.stdout))
}

/// `Sys/GameSettings` of the install (portable: next to the exe), files `<id>.ini`, `<id6 minus
/// region>.ini` (first 3 or 4 characters): Dolphin merges them; GameUnite reads them in that order.
pub fn sys_inis(dolphin_exe: &Path, id: &str) -> Vec<String> {
    let dir = dolphin_exe.with_file_name("Sys").join("GameSettings");
    [id.to_string(), id[..4].to_string(), id[..3].to_string()]
        .iter()
        .filter_map(|n| std::fs::read_to_string(dir.join(format!("{n}.ini"))).ok())
        .collect()
}
```

The intents for a game: role `gamesettings:<id>` is not a fixed role. Add to `gu-emu::known` for Dolphin a role pattern: extend `FileDef.rel` with a `{GAME}` placeholder (`User\GameSettings\{GAME}.ini` relative to the data root: `GameSettings\{GAME}.ini`), add `pub game: Option<String>` to `gu_emu::Intent` (filled for per-game files) and make `Detected::file_path_in` replace `{GAME}` by `intent.game`; add a `FileDef { role: "game", format: SP, rel: &[r"GameSettings\{GAME}.ini"] }` to Dolphin. Write a gu-emu test for it. The registry key then includes the game id (`game:<id>` role in the registry). In the quality source (Task 9): for each code of the chosen kinds, intent `role "game", game id, ["OnFrame_Enabled", "$<name>"]`… Dolphin lists enabled codes as lines `$<name>` under `[OnFrame_Enabled]` (no `=`): the INI editor cannot express a bare line. Use Dolphin's newer format instead if the fixture shows it; otherwise add `Format::IniList` to `gu-emu` (sections whose body is a list of lines; `KeyPath [section, line]`, value `Bool(true)` = present, `Absent` = removed) with its own tests. Check `ref-configs/pc/dolphin/GameSettings/*.ini` (verified files) for the exact format and follow it.

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu -p gu-quality`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu crates/gu-quality
git commit -m "feat(quality): patch kinds, Dolphin codes and per-game files"
```

---

### Task 8: Per-game enhancements — RPCS3

**Files:**
- Modify: `crates/gu-quality/src/games/rpcs3.rs`

Reference: `ref-configs/pc/ps3-patchs.py` (verified): `patch.yml` from the RPCS3 API, `patch_config.yml` written in both `config\` and the root.

- [ ] **Step 1: Failing tests**

```rust
//! RPCS3: PARAM.SFO of the game (TITLE_ID, APP_VER), patches of its official base whose game
//! entry matches, enabled in `patch_config.yml`.

#[cfg(test)]
mod tests {
    use super::*;

    fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
        // Minimal PARAM.SFO: header, index table, key table, data table (UTF-8 strings).
        let mut keys = Vec::new();
        let mut data = Vec::new();
        let mut index = Vec::new();
        for (k, v) in entries {
            let ko = keys.len() as u16;
            keys.extend_from_slice(k.as_bytes());
            keys.push(0);
            let doff = data.len() as u32;
            let mut val = v.as_bytes().to_vec();
            val.push(0);
            let len = val.len() as u32;
            data.extend_from_slice(&val);
            index.extend_from_slice(&ko.to_le_bytes());
            index.extend_from_slice(&0x0204u16.to_le_bytes());
            index.extend_from_slice(&len.to_le_bytes());
            index.extend_from_slice(&len.to_le_bytes());
            index.extend_from_slice(&doff.to_le_bytes());
        }
        let key_off = 20 + index.len() as u32;
        let data_off = key_off + keys.len() as u32;
        let mut out = b"\0PSF".to_vec();
        out.extend_from_slice(&0x0101u32.to_le_bytes());
        out.extend_from_slice(&key_off.to_le_bytes());
        out.extend_from_slice(&data_off.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        out.extend(index);
        out.extend(keys);
        out.extend(data);
        out
    }

    #[test]
    fn reads_param_sfo() {
        let b = sfo(&[("TITLE_ID", "BLUS30443"), ("APP_VER", "01.00")]);
        let p = param_sfo(&b).unwrap();
        assert_eq!((p.title_id.as_str(), p.app_ver.as_str()), ("BLUS30443", "01.00"));
    }

    const PATCH_YML: &str = r#"Version: 1.2

PPU-abc123:
  "Unlock FPS":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00 ]
    Author: x
    Patch Version: 1.0
    Patch:
      - [ be32, 0x1, 0x2 ]
  "Widescreen 21:9":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00, 01.04 ]
    Patch:
      - [ be32, 0x3, 0x4 ]
  "Infinite HP":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00 ]
    Patch:
      - [ be32, 0x5, 0x6 ]
"#;

    #[test]
    fn finds_patches_for_a_serial_and_version() {
        let found = patches_for(PATCH_YML, "BLUS30443", "01.00");
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|p| p.name == "Unlock FPS" && p.kind == crate::games::names::Kind::Fps60 && p.hash == "PPU-abc123"));
        assert!(found.iter().any(|p| p.name == "Widescreen 21:9" && p.title == "Demon's Souls"));
        assert!(patches_for(PATCH_YML, "BLUS30443", "01.04").iter().all(|p| p.name != "Unlock FPS"));
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `~/.cargo/bin/cargo test -p gu-quality rpcs3`
Expected: FAIL.

- [ ] **Step 3: Implement**

```rust
use crate::games::names::{kind, Kind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sfo {
    pub title_id: String,
    pub app_ver: String,
}

pub fn param_sfo(b: &[u8]) -> Option<Sfo> {
    if b.get(0..4)? != b"\0PSF" {
        return None;
    }
    let u32_at = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
    let u16_at = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?));
    let (key_off, data_off, n) = (u32_at(8)? as usize, u32_at(12)? as usize, u32_at(16)? as usize);
    let mut title_id = None;
    let mut app_ver = None;
    for i in 0..n {
        let e = 20 + i * 16;
        let ko = key_off + u16_at(e)? as usize;
        let len = u32_at(e + 4)? as usize;
        let doff = data_off + u32_at(e + 12)? as usize;
        let key_end = b[ko..].iter().position(|c| *c == 0)? + ko;
        let key = std::str::from_utf8(&b[ko..key_end]).ok()?;
        let val = String::from_utf8_lossy(b.get(doff..doff + len)?).trim_end_matches('\0').to_string();
        match key {
            "TITLE_ID" => title_id = Some(val),
            "APP_VER" => app_ver = Some(val),
            _ => {}
        }
    }
    Some(Sfo { title_id: title_id?, app_ver: app_ver.unwrap_or_default() })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    pub hash: String,
    pub name: String,
    pub title: String,
    pub serial: String,
    pub version: String,
    pub kind: Kind,
}

/// Patches of `patch.yml` (RPCS3's format: hash, patch name, `Games:` title → serial → versions)
/// for this serial and version, widescreen or 60 fps only. Parsed line by line by indentation,
/// like the base's own layout (its anchors and lists of bytes are skipped).
pub fn patches_for(patch_yml: &str, serial: &str, version: &str) -> Vec<Patch> {
    let mut out = Vec::new();
    let (mut hash, mut name, mut title) = (String::new(), String::new(), String::new());
    let mut in_games = false;
    for line in patch_yml.lines() {
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        match indent {
            0 => {
                hash = t.trim_end_matches(':').to_string();
                in_games = false;
            }
            2 => {
                name = t.trim_end_matches(':').trim_matches('"').to_string();
                in_games = false;
            }
            4 => in_games = t == "Games:",
            6 if in_games => title = t.trim_end_matches(':').trim_matches('"').to_string(),
            8 if in_games => {
                let Some((s, vers)) = t.split_once(':') else { continue };
                if s.trim().trim_matches('"') != serial {
                    continue;
                }
                let listed = vers.trim().trim_start_matches('[').trim_end_matches(']').split(',').any(|v| v.trim().trim_matches('"') == version || v.trim() == "All");
                if let (true, Some(k)) = (listed, kind(&name)) {
                    out.push(Patch { hash: hash.clone(), name: name.clone(), title: title.clone(), serial: serial.into(), version: version.into(), kind: k });
                }
            }
            _ => {}
        }
    }
    out
}
```

`patch_config.yml` entries (`<hash>: <name>: <title>: <serial>: <version>: enabled: true`, written in both `config\patch_config.yml` and `patch_config.yml`, see `ref-configs/pc/ps3-patchs.py`): add to `gu-emu::known` for RPCS3 the roles `patches` (`config\patch_config.yml`) and `patches-root` (`patch_config.yml`), both `Format::Yaml`. The E0 YAML editor never adds a missing parent: extend it so `set` creates missing parents at the end of the file (`MissingParent` only when a parent exists as a scalar), with a test; keys with `:` or quotes (titles like `"Demon's Souls"`) must be written quoted as RPCS3 writes them: check `ref-configs` output files for the quoting rules and test them.

The base `patch.yml` is downloaded once a week into `cache_dir\quality\rpcs3-patch.yml` from `https://rpcs3.net/compatibility?patch&api=v1&v=1.2` (JSON field `patch`, SHA-256 checked against the JSON field `sha256`; the site may refuse a non-browser User-Agent: `ref-configs` notes Cloudflare accepts a browser-like UA. If refused, use RPCS3's own copy: `<rpcs3>\patches\patch.yml`, which RPCS3 downloads itself).

PS3 games: folder games read `PS3_GAME\PARAM.SFO` (path of the `.ps3` folder); ISO games: read `PS3_GAME/PARAM.SFO` inside the ISO with a small ISO 9660 reader (primary volume descriptor at sector 16, root directory record, walk `PS3_GAME`, read the file extent) — add `games/iso9660.rs` with a test on an ISO built in the test (write the descriptor, one directory, one file by hand: ~60 lines).

- [ ] **Step 4: Run the tests**

Run: `~/.cargo/bin/cargo test -p gu-emu -p gu-quality`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gu-emu crates/gu-quality
git commit -m "feat(quality): RPCS3 patches from its own base"
```

---

### Task 9: Library prefs, `QualitySource`, settings, `--display`

**Files:**
- Create: `crates/gu-library/migrations/0006_quality.sql`, `crates/gu-app/src/quality.rs`
- Modify: `crates/gu-library/src/lib.rs` (migration list), `crates/gu-library/src/user.rs`, `crates/gu-app/src/settings.rs`, `crates/gu-app/src/prepare.rs`, `crates/gu-app/src/cli.rs`, `src-tauri/src/main.rs` (clear the override at start)

- [ ] **Step 1: Migration and library API (failing test first)**

`0006_quality.sql`:

```sql
ALTER TABLE games ADD COLUMN quality_bias INTEGER NOT NULL DEFAULT 0;
ALTER TABLE games ADD COLUMN widescreen INTEGER;
ALTER TABLE games ADD COLUMN fps_patch INTEGER NOT NULL DEFAULT 0;
```

Register it after `0005_manage.sql` in `gu-library/src/lib.rs`. In `user.rs` tests:

```rust
    #[test]
    fn quality_prefs_round_trip() {
        let (lib, id) = lib_with_one_game();
        assert_eq!(lib.game_quality(id).unwrap(), GameQuality { bias: 0, widescreen: None, fps60: false });
        lib.set_game_quality(id, &GameQuality { bias: 1, widescreen: Some(false), fps60: true }).unwrap();
        assert_eq!(lib.game_quality(id).unwrap(), GameQuality { bias: 1, widescreen: Some(false), fps60: true });
    }
```

(use the test helper that the other `user.rs` tests use to create a library with one game.) Implement:

```rust
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameQuality {
    /// -1 smoother, 0 automatic, +1 prettier.
    pub bias: i8,
    /// `None`: automatic (on where a patch exists).
    pub widescreen: Option<bool>,
    pub fps60: bool,
}

impl Library {
    pub fn game_quality(&self, id: GameId) -> Result<GameQuality, LibraryError> {
        Ok(self.conn.query_row(
            "SELECT quality_bias, widescreen, fps_patch FROM games WHERE id = ?1",
            [id],
            |r| Ok(GameQuality { bias: r.get::<_, i64>(0)? as i8, widescreen: r.get::<_, Option<i64>>(1)?.map(|v| v != 0), fps60: r.get::<_, i64>(2)? != 0 }),
        )?)
    }

    pub fn set_game_quality(&self, id: GameId, q: &GameQuality) -> Result<(), LibraryError> {
        self.conn.execute(
            "UPDATE games SET quality_bias = ?2, widescreen = ?3, fps_patch = ?4 WHERE id = ?1",
            rusqlite::params![id, q.bias.clamp(-1, 1) as i64, q.widescreen.map(i64::from), q.fps60 as i64],
        )?;
        Ok(())
    }
}
```

(adapt the connection field and error type names to `gu-library`'s.)

- [ ] **Step 2: Settings**

`settings.rs`:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct QualitySettings {
    /// `None`: automatic from the GPU.
    pub forced_tier: Option<gu_quality::Tier>,
    /// Widescreen patches on where they exist, unless the game says no.
    pub widescreen: bool,
}

impl Default for QualitySettings {
    fn default() -> Self {
        Self { forced_tier: None, widescreen: true }
    }
}
```

and `pub quality: QualitySettings,` in `Settings`.

- [ ] **Step 3: The source (failing test first)**

`crates/gu-app/src/quality.rs`:

```rust
//! Quality domain before a launch.

use crate::prepare::{IntentSource, PrepareCtx};
use gu_emu::{Domain, Intent};
use gu_quality::presets::{intents, QualityCtx};
use gu_quality::{HardwareProbe, Tier};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct QualitySource {
    pub probe: Arc<dyn HardwareProbe>,
    pub override_file: PathBuf,
    pub settings: crate::settings::QualitySettings,
    pub db: PathBuf,
    pub cache_dir: PathBuf,
    /// Dolphin game ids by game file, filled on first launch.
    pub ids: Mutex<std::collections::HashMap<PathBuf, Option<String>>>,
}

impl IntentSource for QualitySource {
    fn domain(&self) -> Domain {
        Domain::Quality
    }

    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
        let lib = gu_library::Library::open(&self.db)?;
        let q = lib.game_quality(ctx.game_id).unwrap_or_default();
        let gpu = self.probe.gpu();
        let base = self.settings.forced_tier.unwrap_or_else(|| Tier::of(gpu.as_ref()));
        let qctx = QualityCtx {
            det: ctx.emulator,
            system: ctx.system,
            display: gu_quality::target::current(self.probe.as_ref(), &self.override_file),
            tier: base.biased(q.bias),
            vendor: gpu.map_or(gu_quality::GpuVendor::Other, |g| g.vendor),
        };
        let mut out = intents(&qctx);
        let widescreen = q.widescreen.unwrap_or(self.settings.widescreen);
        out.extend(crate::quality::per_game(&qctx, ctx, widescreen, q.fps60, &self.cache_dir, &self.ids));
        Ok(out)
    }
}
```

`per_game` (same file) builds the Dolphin and RPCS3 game intents of Tasks 7–8 (codes of the wanted kinds enabled, the others of those kinds disabled); PCSX2's widescreen switch already follows `settings.widescreen` through its preset — pass `widescreen` into `QualityCtx` (add the field) so the PCSX2 preset writes `EnableWideScreenPatches = widescreen`. Test with a fake probe and a Dolphin portable install whose `Sys/GameSettings/GMSE01.ini` has a widescreen code: the intents contain the enabled code.

Register it in `prepare::sources` next to `PadsSource` (if E2 is not merged yet, the list only has this one):

```rust
    Arc::new(crate::quality::QualitySource {
        probe: Arc::new(gu_quality::hardware::DxgiProbe),
        override_file: paths.cache_dir.join("display-target.json"),
        settings: settings.quality.clone(),
        db: paths.db_path(),
        cache_dir: paths.cache_dir.join("quality"),
        ids: Default::default(),
    }),
```

- [ ] **Step 4: `--display` and `--quality`**

CLI: `--display <WxH[@Hz]|clear>` writes or clears `cache_dir\display-target.json` (`gu_quality::target::set_override`); `--quality` prints GPU, display, override, tier and, per known emulator found, the factor for its first system. In `src-tauri/src/main.rs` startup, clear the override (`set_override(file, None)`): spec §7.1 ("effacée au redémarrage").

- [ ] **Step 5: Run all tests**

Run: `~/.cargo/bin/cargo test --workspace`
Expected: PASS.

- [ ] **Step 6: Compare with ref-configs on Wabfall's PC**

Run: `gameunite --prepare "ps2/<a game>" --dry-run`, `gc/<a game>`, `n3ds/<a game>`, `switch/<a game>` with the quality domain on for those emulators (state file), then `gameunite --display 1920x1080@60` and again. Expected: values equal to `pc/emulateurs/*.ini` at 1440 (PCSX2 6, Dolphin 5, Azahar 6, Eden 7) and to `ECHELLES` at 1080 (PCSX2 4… within one step: `factor` at 1080 Very high gives 5 for PS2 — note in decisions whether to lower supersampling for streams). Record the comparison in `docs/manual-tests/emulation-e3.md`.

- [ ] **Step 7: Commit**

```bash
git add -A crates src-tauri
git commit -m "feat(app): quality domain, per-game prefs, --display and --quality"
```

---

### Task 10: UI — Réglages › Qualité and the quick menu

**Files:**
- Modify: `src-tauri/src/commands.rs` (`quality_info`, `game_quality`, `set_game_quality`, `game_quality_options`), `ui/src/lib/api.ts`, `ui/src/lib/settings/items.ts` (`"quality"` after `"emulators"` or after `"launch"`), `ui/src/lib/settings/sections.ts`, `ui/src/lib/quickmenu.ts` (+ test), `ui/src/views/Game.svelte`, i18n

- [ ] **Step 1: Commands**

`quality_info` returns `{ gpu: Option<Gpu>, display: Display, override: Option<Display>, tier: Tier, autoTier: Tier }`. `game_quality(id)` returns `GameQuality`; `set_game_quality(id, q)`. `game_quality_options(id)` returns `{ widescreen: bool, fps60: bool }` = whether the game's emulator base has a patch of that kind (computed like `per_game`, without writing).

- [ ] **Step 2: Failing test of the quick menu entries**

In `ui/src/lib/quickmenu.test.ts` (create if missing):

```ts
import { describe, expect, it } from "vitest";
import { qualityEntries } from "./quickmenu";

describe("quality entries", () => {
  it("shows 60 fps only when a patch exists", () => {
    const e = qualityEntries({ bias: 0, widescreen: null, fps60: false }, { widescreen: true, fps60: false });
    expect(e.map((x) => x.id)).toEqual(["quality", "widescreen"]);
    const f = qualityEntries({ bias: 1, widescreen: null, fps60: true }, { widescreen: false, fps60: true });
    expect(f.map((x) => x.id)).toEqual(["quality", "fps60"]);
    expect(f[0].value).toBe("Plus beau");
  });
});
```

- [ ] **Step 3: Implement**

```ts
import type { GameQuality } from "./bindings/GameQuality";
import { t } from "./i18n";

export type QualityEntry = { id: "quality" | "widescreen" | "fps60"; label: string; value: string };

export function qualityEntries(q: GameQuality, has: { widescreen: boolean; fps60: boolean }): QualityEntry[] {
  const out: QualityEntry[] = [{ id: "quality", label: t("quality.game"), value: t(q.bias > 0 ? "quality.prettier" : q.bias < 0 ? "quality.smoother" : "quality.auto") }];
  if (has.widescreen) out.push({ id: "widescreen", label: t("quality.widescreen"), value: t(q.widescreen === false ? "off" : "on") });
  if (has.fps60) out.push({ id: "fps60", label: t("quality.fps60"), value: t(q.fps60 ? "on" : "off") });
  return out;
}
```

Wire them in the game's quick menu (`quickmenu.ts` builds the game menu: add the entries when the game is not a PC game; « Qualité » opens a choice Plus fluide / Automatique / Plus beau; « 60 fps » opens a confirmation with `t("quality.fps60.warning")` first). Réglages › Qualité items: info lines GPU, screen, tier (auto), a choice `quality.forcedTier` (Automatique, Léger, Moyen, Élevé, Très élevé), a toggle `quality.widescreen`.

Strings (`fr.json`, then `en.json`):

```json
  "set.section.quality": "Qualité",
  "quality.gpu": "Carte graphique",
  "quality.screen": "Écran",
  "quality.tier": "Niveau",
  "quality.tier.auto": "Automatique ({tier})",
  "quality.tier.light": "Léger",
  "quality.tier.medium": "Moyen",
  "quality.tier.high": "Élevé",
  "quality.tier.very_high": "Très élevé",
  "quality.widescreen.default": "Écran large quand un patch existe",
  "quality.game": "Qualité",
  "quality.auto": "Automatique",
  "quality.prettier": "Plus beau",
  "quality.smoother": "Plus fluide",
  "quality.widescreen": "Écran large",
  "quality.fps60": "60 images/s",
  "quality.fps60.warning": "Ce patch vient de la base de l'émulateur. Dans certains jeux il accélère aussi la vitesse du jeu ou casse des scènes : désactivez-le si c'est le cas."
```

- [ ] **Step 4: Run the UI tests**

Run: `npx vitest run && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add -A ui src-tauri
git commit -m "feat(ui): quality settings and per-game quality in the quick menu"
```

---

### Task 11: Manual checks, decisions

**Files:**
- Create: `docs/manual-tests/emulation-e3.md`
- Modify: spec (decisions)

- [ ] **Step 1: Manual checks**

```markdown
# Vérifications manuelles — émulation E3 (qualité)

Avant : ne plus lancer `pc/emulateurs-boost.ps1` ; dans `pc/mode-jeu.py`, remplacer `ECHELLES` par `gameunite --display <WxH@Hz>` au début et `--display clear` à la fin.
- [ ] `--quality` : RTX 5070, 3440×1440 @ 144, Très élevé.
- [ ] Valeurs écrites à 1440 lignes = celles de ref-configs (PCSX2 6x, Dolphin 5x, Azahar 6x, Eden 3x) ; tableau de comparaison ci-dessous.
- [ ] Streaming 1080p (Mac, téléphone) : définitions plus basses, jeu fluide.
- [ ] « Plus fluide » sur un jeu PS2 lourd : un cran plus bas au lancement suivant.
- [ ] Écran large : Okami ou Vice City en 16:9 (PCSX2), Sunshine (Dolphin, code de sa base), Demon's Souls (RPCS3, patch 21:9).
- [ ] 60 fps : proposé seulement pour les jeux qui ont un patch ; avertissement affiché.
- [ ] Machine virtuelle sans GPU dédié : niveau Léger, jeux 2D et PS1 jouables.
- [ ] Rendre la main (Qualité) : fichiers d'avant.
```

- [ ] **Step 2: Decisions**

Append to the spec (`## 18. Décisions prises pendant E3`): maximums par niveau calés sur les valeurs vérifiées de ref-configs ; Azahar à 1 pour 1 quel que soit le niveau ; écran principal seulement (pas l'écran de la fenêtre) ; format `[OnFrame_Enabled]` de Dolphin (`Format::IniList` ou non, selon la vérification) ; source de `patch.yml` retenue ; PCSX2 sans patch 60 fps en v1 (ses patchs 60 fps vivent dans `patches.zip`, à voir plus tard) ; décision sur le sur-échantillonnage en streaming.

- [ ] **Step 3: Full checks and commit**

Run: `~/.cargo/bin/cargo fmt --all && ~/.cargo/bin/cargo clippy --workspace --all-targets -- -D warnings && ~/.cargo/bin/cargo test --workspace && npx vitest run && npm run check`
Expected: all green.

```bash
git add -A
git commit -m "docs(emulation): E3 decisions and manual checks"
```
