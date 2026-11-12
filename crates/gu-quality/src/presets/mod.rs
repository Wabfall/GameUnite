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
        let det = detect(&d.path().join(exe), &RealDirs).unwrap();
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
        let det = detect(&d.path().join(exe), &RealDirs).unwrap();
        (d, det)
    }

    pub fn value(intents: &[Intent], path: &[&str]) -> Option<String> {
        intents
            .iter()
            .find(|i| i.key.0 == path)
            .and_then(|i| i.value.text())
    }
}
