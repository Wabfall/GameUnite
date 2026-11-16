//! Quality domain before a launch: emulator presets, per-game codes and patches.

use crate::prepare::{IntentSource, PrepareCtx};
use crate::settings::QualitySettings;
use gu_emu::{Detected, Domain, Intent, KeyPath, Value};
use gu_http::Http;
use gu_quality::games::{self, Kind};
use gu_quality::hardware::{Display, Gpu};
use gu_quality::presets::{intents, QualityCtx};
use gu_quality::{HardwareProbe, Tier};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use ts_rs::TS;

pub struct QualitySource {
    pub probe: Arc<dyn HardwareProbe>,
    pub override_file: PathBuf,
    pub settings: QualitySettings,
    pub db: PathBuf,
    pub cache_dir: PathBuf,
    /// Dolphin game ids by game file, filled on first launch.
    pub ids: Mutex<HashMap<PathBuf, Option<String>>>,
    /// `None` in tests and when the network is unavailable: a launch never panics.
    pub http: Option<Arc<dyn Http>>,
}

impl IntentSource for QualitySource {
    fn domain(&self) -> Domain {
        Domain::Quality
    }

    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
        let lib = gu_library::Library::open(&self.db)?;
        let q = lib.game_quality(ctx.game_id).unwrap_or_default();
        let gpu = self.probe.gpu();
        let base = self
            .settings
            .forced_tier
            .unwrap_or_else(|| Tier::of(gpu.as_ref()));
        let display = gu_quality::target::current(self.probe.as_ref(), &self.override_file);
        let qctx = QualityCtx {
            det: ctx.emulator,
            system: ctx.system,
            display,
            tier: base.biased(q.bias),
            vendor: gpu.map_or(gu_quality::GpuVendor::Other, |g| g.vendor),
            widescreen: q
                .widescreen
                .unwrap_or(self.settings.widescreen && is_wide(display.width, display.height)),
        };
        let mut out = intents(&qctx);
        out.extend(per_game(
            &qctx,
            ctx,
            qctx.widescreen,
            q.fps60,
            &self.cache_dir,
            &self.ids,
            self.http.as_deref(),
        ));
        Ok(out)
    }
}

/// Dolphin codes and RPCS3 patches of this game, enabled or disabled from its preferences.
fn per_game(
    qctx: &QualityCtx,
    ctx: &PrepareCtx,
    widescreen: bool,
    fps60: bool,
    cache_dir: &Path,
    ids: &Mutex<HashMap<PathBuf, Option<String>>>,
    http: Option<&dyn Http>,
) -> Vec<Intent> {
    let mut out = Vec::new();
    if qctx.det.def.id == "dolphin" {
        let id = {
            let mut cache = ids.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(id) = cache.get(ctx.game_path) {
                id.clone()
            } else {
                let id = games::dolphin::game_id(&qctx.det.exe, ctx.game_path);
                cache.insert(ctx.game_path.to_path_buf(), id.clone());
                id
            }
        };
        let Some(id) = id else {
            return out;
        };
        for sys_ini in games::dolphin::sys_inis(&qctx.det.exe, &id) {
            for (name, kind) in games::dolphin::codes(&sys_ini) {
                let wanted = match kind {
                    Kind::Widescreen => widescreen,
                    Kind::Fps60 => fps60,
                };
                let why = if wanted {
                    format!("code « {name} » activé (Dolphin)")
                } else {
                    format!("code « {name} » désactivé (Dolphin)")
                };
                let line = format!("${name}");
                out.push(
                    Intent::new(
                        "game",
                        KeyPath::new(&["OnFrame_Enabled", line.as_str()]),
                        Value::Bool(wanted),
                        Domain::Quality,
                        why,
                    )
                    .with_game(id.clone()),
                );
            }
        }
    }
    if qctx.det.def.id == "rpcs3" {
        if let Some(sfo) = games::rpcs3::param_sfo_of_game(ctx.game_path) {
            let yml = match http {
                Some(h) => games::rpcs3::load_patch_yml(
                    h,
                    &cache_dir.join("rpcs3-patch.yml"),
                    &qctx.det.root,
                    chrono::Utc::now().timestamp(),
                ),
                None => {
                    std::fs::read_to_string(qctx.det.root.join("patches").join("patch.yml")).ok()
                }
            };
            if let Some(yml) = yml {
                for p in games::rpcs3::patches_for(&yml, &sfo.title_id, &sfo.app_ver) {
                    let wanted = match p.kind {
                        Kind::Widescreen => widescreen,
                        Kind::Fps60 => fps60,
                    };
                    out.extend(games::rpcs3::patch_intents(&p, wanted));
                }
            }
        }
    }
    out
}

/// What the quality page shows: the hardware, the screen and the tiers.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QualityInfo {
    pub gpu: Option<Gpu>,
    pub display: Display,
    #[serde(rename = "override")]
    pub display_override: Option<Display>,
    pub tier: Tier,
    pub auto_tier: Tier,
}

#[derive(serde::Deserialize)]
struct SavedDisplay {
    width: u32,
    height: u32,
    hz: u32,
}

fn override_display(file: &Path) -> Option<Display> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<SavedDisplay>(&s).ok())
        .map(|s| Display {
            width: s.width,
            height: s.height,
            hz: s.hz,
        })
}

pub fn quality_info(
    probe: &dyn HardwareProbe,
    override_file: &Path,
    settings: &QualitySettings,
    bias: i8,
) -> QualityInfo {
    let gpu = probe.gpu();
    let auto_tier = Tier::of(gpu.as_ref());
    let display_override = override_display(override_file);
    let display = display_override
        .or_else(|| probe.display())
        .unwrap_or(Display {
            width: 1920,
            height: 1080,
            hz: 60,
        });
    QualityInfo {
        gpu,
        display,
        display_override,
        tier: settings.forced_tier.unwrap_or(auto_tier).biased(bias),
        auto_tier,
    }
}

/// Enhancements the game's emulator base offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameQualityOptions {
    pub widescreen: bool,
    pub fps60: bool,
}

pub fn game_options_for(
    det: &Detected,
    _system: &str,
    game_path: &Path,
    cache_dir: &Path,
) -> GameQualityOptions {
    let mut o = GameQualityOptions {
        widescreen: false,
        fps60: false,
    };
    match det.def.id {
        "dolphin" => {
            let Some(id) = games::dolphin::game_id(&det.exe, game_path) else {
                return o;
            };
            for ini in games::dolphin::sys_inis(&det.exe, &id) {
                for (_, kind) in games::dolphin::codes(&ini) {
                    match kind {
                        Kind::Widescreen => o.widescreen = true,
                        Kind::Fps60 => o.fps60 = true,
                    }
                }
            }
        }
        "rpcs3" => {
            let Some(sfo) = games::rpcs3::param_sfo_of_game(game_path) else {
                return o;
            };
            let yml = std::fs::read_to_string(cache_dir.join("rpcs3-patch.yml"))
                .or_else(|_| std::fs::read_to_string(det.root.join("patches").join("patch.yml")));
            if let Ok(yml) = yml {
                for p in games::rpcs3::patches_for(&yml, &sfo.title_id, &sfo.app_ver) {
                    match p.kind {
                        Kind::Widescreen => o.widescreen = true,
                        Kind::Fps60 => o.fps60 = true,
                    }
                }
            }
        }
        _ => {}
    }
    o
}

/// The screen of the moment (the PC's, or Apollo's virtual one sized for the Moonlight
/// client) is 16:9 or wider: widescreen patches turn a 4:3 game into 16:9, which a 16:10
/// screen (a Mac's) shows letterboxed. The global setting means "when the screen is that
/// wide"; a game's own choice still wins.
fn is_wide(width: u32, height: u32) -> bool {
    height > 0 && u64::from(width) * 100 >= u64::from(height) * 170
}

#[cfg(test)]
mod tests {

    #[test]
    fn widescreen_follows_the_screen_shape() {
        assert!(is_wide(3440, 1440));
        assert!(is_wide(1920, 1080));
        assert!(!is_wide(2560, 1600), "16:10: a Mac");
        assert!(!is_wide(1680, 1050), "16:10");
        assert!(!is_wide(1024, 768), "4:3");
        assert!(!is_wide(1080, 2340), "portrait");
    }
    use super::*;
    use gu_core::SystemInfo;
    use gu_library::{ImportBatch, ImportGame, ImportSystem};
    use gu_quality::hardware::GpuVendor;
    use gu_quality::presets::QualityCtx;
    use gu_quality::Tier;
    use std::path::PathBuf;

    struct FakeProbe;

    impl HardwareProbe for FakeProbe {
        fn gpu(&self) -> Option<Gpu> {
            Some(Gpu {
                name: "Fake GPU".into(),
                vendor: GpuVendor::Nvidia,
                vram_mb: 8192,
                integrated: false,
            })
        }

        fn display(&self) -> Option<Display> {
            Some(Display {
                width: 2560,
                height: 1440,
                hz: 144,
            })
        }
    }

    fn ctx_for<'a>(det: &'a Detected, system: &'a str, game: &'a Path) -> PrepareCtx<'a> {
        PrepareCtx {
            emulator: det,
            system,
            game_path: game,
            game_id: 1,
        }
    }

    fn qctx_for<'a>(det: &'a Detected, system: &'a str, widescreen: bool) -> QualityCtx<'a> {
        QualityCtx {
            det,
            system,
            display: Display {
                width: 2560,
                height: 1440,
                hz: 144,
            },
            tier: Tier::High,
            vendor: GpuVendor::Nvidia,
            widescreen,
        }
    }

    const SYS_INI: &str = "[OnFrame]\n$16:9 Widescreen\n0x80001234:dword:0x3F800000\n$60 FPS\n0x80005678:byte:0x01\n$Moon Jump\n0x1:byte:0x1\n";

    #[test]
    fn dolphin_codes_follow_the_game_preferences() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("Dolphin.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::create_dir_all(t.path().join("User")).unwrap();
        let sys = t.path().join("Sys").join("GameSettings");
        std::fs::create_dir_all(&sys).unwrap();
        std::fs::write(sys.join("GMSE01.ini"), SYS_INI).unwrap();
        let game = t.path().join("Sunshine.iso");
        std::fs::write(&game, b"").unwrap();
        let det = gu_emu::detect(&exe, &gu_emu::SandboxDirs::windows(t.path())).unwrap();
        let ctx = ctx_for(&det, "gc", &game);
        let qctx = qctx_for(&det, "gc", true);
        let ids = Mutex::new(HashMap::from([(game.clone(), Some("GMSE01".to_string()))]));

        let out = per_game(&qctx, &ctx, true, false, t.path(), &ids, None);
        let find = |name: &str| {
            out.iter()
                .find(|i| i.key.0 == vec!["OnFrame_Enabled".to_string(), name.to_string()])
                .unwrap_or_else(|| panic!("no intent for {name}: {out:?}"))
        };
        let wide = find("$16:9 Widescreen");
        assert_eq!(wide.value, Value::Bool(true));
        assert_eq!(wide.role, "game");
        assert_eq!(wide.game.as_deref(), Some("GMSE01"));
        let fps = find("$60 FPS");
        assert_eq!(fps.value, Value::Bool(false));
        assert_eq!(fps.game.as_deref(), Some("GMSE01"));
        assert!(out.iter().all(|i| !i.key.joined().contains("Moon Jump")));
    }

    fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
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

    const PATCH_YML: &str = r#"Version: 1.2

PPU-abc123:
  "Unlock FPS":
    Games:
      "Demon's Souls":
        BLUS30443: [ 01.00 ]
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
    fn rpcs3_patches_follow_the_game_preferences_without_http() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("rpcs3.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::create_dir_all(t.path().join("patches")).unwrap();
        std::fs::write(t.path().join("patches").join("patch.yml"), PATCH_YML).unwrap();
        let game = t.path().join("Demon's Souls");
        let sfo_dir = game.join("PS3_GAME");
        std::fs::create_dir_all(&sfo_dir).unwrap();
        std::fs::write(
            sfo_dir.join("PARAM.SFO"),
            sfo(&[("TITLE_ID", "BLUS30443"), ("APP_VER", "01.00")]),
        )
        .unwrap();
        let det = gu_emu::detect(&exe, &gu_emu::SandboxDirs::windows(t.path())).unwrap();
        let ctx = ctx_for(&det, "ps3", &game);
        let qctx = qctx_for(&det, "ps3", true);
        let ids = Mutex::new(HashMap::new());
        let cache = t.path().join("quality");

        let out = per_game(&qctx, &ctx, true, false, &cache, &ids, None);
        let has = |name: &str, enabled: bool| {
            out.iter().any(|i| {
                i.key.0
                    == vec![
                        "PPU-abc123".to_string(),
                        name.to_string(),
                        "Demon's Souls".to_string(),
                        "BLUS30443".to_string(),
                        "01.00".to_string(),
                        "enabled".to_string(),
                    ]
                    && i.value == Value::Bool(enabled)
            })
        };
        assert!(has("Widescreen 21:9", true), "{out:?}");
        assert!(has("Unlock FPS", false), "{out:?}");
        assert!(out.iter().all(|i| !i.key.joined().contains("Infinite HP")));
    }

    fn library_with_a_game(dir: &Path) -> (std::path::PathBuf, gu_core::GameId) {
        let db = dir.join("gameunite.db");
        let mut lib = gu_library::Library::open(&db).unwrap();
        let batch = ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "ps2".into(),
                    name: "PS2".into(),
                    full_name: "PlayStation 2".into(),
                    manufacturer: None,
                    year: None,
                    rom_dir: PathBuf::from("D:/roms/ps2"),
                    extensions: vec![".iso".into()],
                    platform_ids: vec![],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: None,
                games: vec![ImportGame::new("Okami.iso", "Okami", "esde")],
            }],
            collections: vec![],
        };
        lib.apply_import(&batch, 1).unwrap();
        let id = lib.game_id("ps2", "Okami.iso").unwrap().unwrap();
        (db, id)
    }

    #[test]
    fn pcsx2_widescreen_follows_the_setting() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("pcsx2-qt.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(t.path().join("portable.ini"), b"").unwrap();
        std::fs::create_dir_all(t.path().join("inis")).unwrap();
        let det = gu_emu::detect(&exe, &gu_emu::SandboxDirs::windows(t.path())).unwrap();
        let (db, id) = library_with_a_game(t.path());
        let game = t.path().join("Okami.iso");
        let ctx = PrepareCtx {
            emulator: &det,
            system: "ps2",
            game_path: &game,
            game_id: id,
        };

        let mut src = QualitySource {
            probe: Arc::new(FakeProbe),
            override_file: t.path().join("display-target.json"),
            settings: QualitySettings::default(),
            db,
            cache_dir: t.path().join("quality"),
            ids: Mutex::new(HashMap::new()),
            http: None,
        };
        let widescreen = |i: &[Intent]| {
            i.iter()
                .find(|i| i.key.0 == ["EmuCore", "EnableWideScreenPatches"])
                .and_then(|i| i.value.text())
        };
        let out = src.intents(&ctx).unwrap();
        assert_eq!(widescreen(&out).as_deref(), Some("true"));

        src.settings.widescreen = false;
        let out = src.intents(&ctx).unwrap();
        assert_eq!(widescreen(&out).as_deref(), Some("false"));
    }

    #[test]
    fn quality_info_reads_the_override_and_the_bias() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("display-target.json");
        let settings = QualitySettings::default();
        let info = quality_info(&FakeProbe, &file, &settings, 0);
        assert_eq!(info.display.height, 1440);
        assert_eq!(info.auto_tier, Tier::High);
        assert_eq!(info.tier, Tier::High);
        assert_eq!(info.display_override, None);

        gu_quality::target::set_override(
            &file,
            Some(Display {
                width: 1920,
                height: 1080,
                hz: 60,
            }),
        )
        .unwrap();
        let info = quality_info(&FakeProbe, &file, &settings, 1);
        assert_eq!(info.display.height, 1080);
        assert_eq!(info.display_override.map(|d| d.height), Some(1080));
        assert_eq!(info.tier, Tier::VeryHigh);
    }
}
