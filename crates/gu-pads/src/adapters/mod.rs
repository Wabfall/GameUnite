//! Players and hotkeys -> intents, one module per emulator.

pub mod azahar;
pub mod cemu;
pub mod dolphin;
pub mod eden;
pub mod melonds;
pub mod mgba;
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
    matches!(
        system,
        "nes"
            | "snes"
            | "n64"
            | "gb"
            | "gbc"
            | "gba"
            | "nds"
            | "n3ds"
            | "gc"
            | "wii"
            | "wiiu"
            | "switch"
            | "virtualboy"
            | "famicom"
            | "sfc"
    )
}

/// Intents for the emulator of `ctx.det`; empty for an emulator without an adapter.
pub fn intents(ctx: &PadCtx) -> Vec<Intent> {
    if ctx.players.is_empty() {
        return Vec::new();
    }
    let mut out = match ctx.det.def.id {
        "pcsx2" => pcsx2::intents(ctx, pcsx2::Flavor::Pcsx2),
        "duckstation" => pcsx2::intents(ctx, pcsx2::Flavor::DuckStation),
        "retroarch" => retroarch::intents(ctx),
        "dolphin" => dolphin::intents(ctx),
        "azahar" => azahar::intents(ctx),
        "eden" => eden::intents(ctx),
        "melonds" => melonds::intents(ctx),
        "mgba" => mgba::intents(ctx),
        "ryujinx" => ryujinx::intents(ctx),
        "cemu" => cemu::intents(ctx),
        "rpcs3" => rpcs3::intents(ctx),
        "xemu" => xemu::intents(ctx),
        _ => Vec::new(),
    };
    out.extend(no_quit_confirmation(ctx.det.def.id));
    out
}

/// Settings that remove the emulator's quit confirmation (spec emulation §6.3).
pub fn no_quit_confirmation(id: &str) -> Vec<Intent> {
    use gu_emu::{Domain, KeyPath, Value};
    let i = |sec: &str, k: &str, v: &str| {
        Intent::new(
            "main",
            KeyPath::new(&[sec, k]),
            Value::str(v),
            Domain::Pads,
            "pas de confirmation à la fermeture",
        )
    };
    match id {
        "pcsx2" => vec![i("UI", "ConfirmShutdown", "false")],
        "duckstation" => vec![i("Main", "ConfirmPowerOff", "false")],
        "dolphin" => vec![i("Interface", "ConfirmStop", "False")],
        "eden" => vec![
            i("UI", "confirmStop", "2"),
            i("UI", "confirmStop\\default", "false"),
        ],
        "azahar" => vec![
            i("UI", "confirmClose", "false"),
            i("UI", "confirmClose\\default", "false"),
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_confirmations_are_turned_off() {
        let get = |id: &str| {
            no_quit_confirmation(id)
                .into_iter()
                .map(|i| (i.key.joined(), i.value.text().unwrap_or_default()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            get("pcsx2"),
            vec![("UI › ConfirmShutdown".to_string(), "false".to_string())]
        );
        assert_eq!(
            get("dolphin"),
            vec![("Interface › ConfirmStop".to_string(), "False".to_string())]
        );
        assert_eq!(
            get("eden"),
            vec![
                ("UI › confirmStop".to_string(), "2".to_string()),
                ("UI › confirmStop\\default".to_string(), "false".to_string())
            ]
        );
        assert_eq!(
            get("azahar"),
            vec![
                ("UI › confirmClose".to_string(), "false".to_string()),
                (
                    "UI › confirmClose\\default".to_string(),
                    "false".to_string()
                )
            ]
        );
        assert!(
            get("retroarch").is_empty(),
            "RetroArch handles its own exit"
        );
    }
}

#[cfg(test)]
#[allow(dead_code)]
pub(crate) mod test_util {
    use crate::model::{Pad, PadType, Player};
    use gu_emu::{apply, detect, ApplyOpts, Detected, Intent, Registry, SandboxDirs};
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
            apple: true,
            mapping: String::new(),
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
            apple: true,
            mapping: String::new(),
        }
    }

    pub fn players(pads: Vec<Pad>) -> Vec<Player> {
        pads.into_iter()
            .enumerate()
            .map(|(i, pad)| Player {
                n: i as u8 + 1,
                pad,
            })
            .collect()
    }

    /// A portable install of `exe` in a temp folder, with `files` (relative path, fixture) copied in.
    pub fn install(
        exe: &str,
        markers: &[&str],
        files: &[(&str, &str)],
    ) -> (tempfile::TempDir, Detected) {
        let d = tempfile::tempdir().unwrap();
        let fx = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures");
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
        let det = detect(&d.path().join(exe), &SandboxDirs::windows(d.path())).unwrap();
        (d, det)
    }

    /// Applies the intents for real; returns the file's new text.
    pub fn applied(det: &Detected, intents: &[Intent], file: &Path) -> String {
        let mut reg = Registry::default();
        let r = apply(
            det,
            intents,
            &mut reg,
            &ApplyOpts {
                dry_run: false,
                is_running: &|_| false,
                env: &SandboxDirs::windows(det.exe.parent().unwrap()),
                now: 0,
            },
        );
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        std::fs::read_to_string(file).unwrap()
    }
}
