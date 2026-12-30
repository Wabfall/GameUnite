//! Settings per emulator → intents.

pub mod azahar;
pub mod cemu;
pub mod dolphin;
pub mod duckstation;
pub mod eden;
pub mod flycast;
pub mod melonds;
pub mod mgba;
pub mod pcsx2;
pub mod ppsspp;
pub mod retroarch;
pub mod rpcs3;
pub mod scummvm;
pub mod vita3k;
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
    pub widescreen: bool,
}

impl QualityCtx<'_> {
    pub fn factor(&self) -> u32 {
        crate::scale::factor(
            self.system,
            self.display.height,
            self.tier,
            crate::scale::cap(self.det.def.id, self.tier),
        )
    }

    /// Vulkan, except Direct3D 12 on an Intel GPU of a Windows PC for the emulators that have
    /// it (Direct3D exists on Windows only).
    pub fn vulkan(&self) -> bool {
        !cfg!(windows) || self.vendor != GpuVendor::Intel
    }

    /// The emulator's own Metal renderer on macOS, where it has one (Dolphin, DuckStation):
    /// Vulkan there goes through MoltenVK.
    pub fn metal(&self) -> bool {
        cfg!(target_os = "macos")
    }

    /// The renderer name of Dolphin and DuckStation: Metal on macOS, else Vulkan or Direct3D 12.
    pub fn native_backend(&self) -> &'static str {
        if self.metal() {
            "Metal"
        } else if self.vulkan() {
            "Vulkan"
        } else {
            "D3D12"
        }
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
        "flycast" => flycast::intents(ctx),
        "melonds" => melonds::intents(ctx),
        "mgba" => mgba::intents(ctx),
        "scummvm" => scummvm::intents(ctx),
        "cemu" => cemu::intents(ctx),
        "rpcs3" => rpcs3::intents(ctx),
        "vita3k" => vita3k::intents(ctx),
        "xemu" => xemu::intents(ctx),
        "xenia" => xenia::intents(ctx),
        "retroarch" => retroarch::intents(ctx),
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod test_util {
    use super::*;
    use gu_emu::{detect, SandboxDirs};

    pub fn ctx_for<'a>(
        det: &'a Detected,
        system: &'a str,
        height: u32,
        tier: Tier,
    ) -> QualityCtx<'a> {
        QualityCtx {
            det,
            system,
            display: Display {
                width: height * 21 / 9,
                height,
                hz: 144,
            },
            tier,
            vendor: GpuVendor::Nvidia,
            widescreen: true,
        }
    }

    /// A portable install with no file: intents are checked as values, not as file text.
    pub fn det(exe: &str, markers: &[&str]) -> (tempfile::TempDir, Detected) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(exe), b"").unwrap();
        for m in markers {
            std::fs::write(d.path().join(m), b"").unwrap();
        }
        let det = detect(&d.path().join(exe), &SandboxDirs::windows(d.path())).unwrap();
        (d, det)
    }

    /// A portable install with folders for the Qt-emulator markers (Dolphin `User`, Azahar/Eden
    /// `user`): intents are checked as values, not as file text.
    pub fn det_dir(exe: &str, dirs: &[&str]) -> (tempfile::TempDir, Detected) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(exe), b"").unwrap();
        for m in dirs {
            std::fs::create_dir_all(d.path().join(m)).unwrap();
        }
        let det = detect(&d.path().join(exe), &SandboxDirs::windows(d.path())).unwrap();
        (d, det)
    }

    /// What Dolphin and DuckStation get here for a GPU that gets `windows` on Windows.
    pub fn backend(windows: &'static str) -> &'static str {
        if cfg!(target_os = "macos") {
            "Metal"
        } else if cfg!(windows) {
            windows
        } else {
            "Vulkan"
        }
    }

    pub fn value(intents: &[Intent], path: &[&str]) -> Option<String> {
        intents
            .iter()
            .find(|i| i.key.0 == path)
            .and_then(|i| i.value.text())
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::*;
    use super::*;

    /// Before its first start an emulator has written no file: GameUnite writes the first one.
    #[test]
    fn an_emulator_that_never_started_gets_its_picture() {
        for (exe, system, text) in [
            (
                "flycast.exe",
                "dreamcast",
                "[config]\nrend.Resolution = 1920\nrend.AnisotropicFiltering = 16\n",
            ),
            (
                "melonDS.exe",
                "nds",
                "[3D]\nRenderer = 1\n\n[3D.GL]\nScaleFactor = 6\n",
            ),
            (
                "Vita3K.exe",
                "psvita",
                "resolution-multiplier: 2\nanisotropic-filtering: 16\n",
            ),
        ] {
            let (_d, det) = det(exe, &[]);
            let mut doc = gu_emu::open(det.file_def("main").unwrap().format, "").unwrap();
            for i in intents(&ctx_for(&det, system, 1080, Tier::High)) {
                doc.set(&i.key, &i.value).unwrap();
            }
            assert_eq!(doc.render().trim_start(), text, "{exe}");
        }
    }
}
