//! Before every launch: the intents of the enabled domains for the emulator about to start,
//! applied by `gu-emu` (spec emulation §4.4). Never blocks a launch.

use gu_core::AppPaths;
use gu_emu::{apply, detect, ApplyOpts, Detected, Domain, Intent, Registry, Report};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Domains GameUnite manages, per emulator id (`etat.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmuState {
    pub emulators: BTreeMap<String, Managed>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Managed {
    pub pads: bool,
    pub quality: bool,
    pub cheevos: bool,
    /// The user was asked once whether GameUnite may manage this emulator.
    pub asked: bool,
}

impl Managed {
    pub fn has(&self, d: Domain) -> bool {
        match d {
            Domain::Pads => self.pads,
            Domain::Quality => self.quality,
            Domain::Cheevos => self.cheevos,
            Domain::Test => true,
        }
    }
}

/// What a domain needs to compute its intents.
pub struct PrepareCtx<'a> {
    pub emulator: &'a Detected,
    /// `<system>` of the game.
    pub system: &'a str,
    /// Absolute path of the game file (empty for a store game).
    pub game_path: &'a Path,
    pub game_id: gu_core::GameId,
}

pub trait IntentSource: Send + Sync {
    fn domain(&self) -> Domain;
    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>>;
}

/// The intent sources of the domains. Empty in E0; E2, E3 and E4 add theirs here.
pub fn sources(
    settings: &crate::settings::Settings,
    paths: &AppPaths,
    secrets: Arc<dyn crate::credentials::Secrets>,
) -> Vec<Arc<dyn IntentSource>> {
    vec![
        Arc::new(crate::pads::PadsSource {
            pads: Arc::new(gu_pads::sdl::Sdl3::locate()),
            players_file: paths.emulators_config_dir().join("players.json"),
            hotkeys: settings.input.game_hotkeys.clone(),
        }),
        Arc::new(crate::quality::QualitySource {
            probe: Arc::new(gu_quality::hardware::Probe),
            override_file: paths.cache_dir.join("display-target.json"),
            settings: settings.quality.clone(),
            db: paths.db_path(),
            cache_dir: paths.cache_dir.join("quality"),
            ids: Default::default(),
            http: gu_http::ReqwestHttp::on_own_thread()
                .map(|h| Arc::new(h) as Arc<dyn gu_http::Http>),
        }),
        Arc::new(crate::cheevos::CheevosSource {
            secrets,
            hardcore: settings.cheevos.hardcore,
        }),
    ]
}

/// Whether two executable paths are the same file. Windows paths ignore case and accept both
/// separators; a junction (Scoop's `current`) is followed when the files exist.
fn same_exe(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    if norm(a) == norm(b) {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => norm(&x) == norm(&y),
        _ => false,
    }
}

/// Runs the intent sources for one emulator.
pub struct Preparer {
    dir: PathBuf,
    sources: Vec<Arc<dyn IntentSource>>,
    is_running: Arc<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl std::fmt::Debug for Preparer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Preparer({} sources)", self.sources.len())
    }
}

impl Preparer {
    pub fn new(
        dir: PathBuf,
        sources: Vec<Arc<dyn IntentSource>>,
        is_running: Arc<dyn Fn(&Path) -> bool + Send + Sync>,
    ) -> Self {
        Self {
            dir,
            sources,
            is_running,
        }
    }

    /// The real one: sources of the enabled domains (added by later milestones), processes
    /// read from Windows.
    pub fn from_paths(paths: &AppPaths, sources: Vec<Arc<dyn IntentSource>>) -> Self {
        Self::new(
            paths.emulators_config_dir(),
            sources,
            Arc::new(|exe: &Path| {
                gu_launcher::processes()
                    .iter()
                    .any(|(_, p)| same_exe(p, exe))
            }),
        )
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join("etat.json")
    }

    pub fn registry_path(&self, id: &str) -> PathBuf {
        self.dir.join(id).join("registre.json")
    }

    pub fn state(&self) -> EmuState {
        std::fs::read_to_string(self.state_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_state(&self, s: &EmuState) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(s).map_err(std::io::Error::other)?;
        gu_emu::apply::write_atomic(&self.state_path(), &text)
    }

    /// The user has been asked about this emulator: never ask again.
    pub fn mark_asked(&self, id: &str) {
        let mut s = self.state();
        s.emulators.entry(id.to_string()).or_default().asked = true;
        if let Err(e) = self.save_state(&s) {
            tracing::warn!("asked state: {e}");
        }
    }

    /// `None`: not an emulator GameUnite knows. Errors of a source are reported, not raised.
    pub fn run(
        &self,
        exe: &Path,
        system: &str,
        game_path: &Path,
        game_id: gu_core::GameId,
        dry_run: bool,
    ) -> Option<Report> {
        let det = detect(exe, &gu_emu::RealDirs)?;
        Some(self.run_detected(&det, system, game_path, game_id, dry_run))
    }

    /// Runs the sources and apply for an emulator whose data root is already known: Android's
    /// shared configuration folder, or a test.
    pub fn run_detected(
        &self,
        det: &Detected,
        system: &str,
        game_path: &Path,
        game_id: gu_core::GameId,
        dry_run: bool,
    ) -> Report {
        let managed = self
            .state()
            .emulators
            .get(det.def.id)
            .cloned()
            .unwrap_or_default();
        let ctx = PrepareCtx {
            emulator: det,
            system,
            game_path,
            game_id,
        };
        let mut intents = Vec::new();
        let mut errors = Vec::new();
        for s in self.sources.iter().filter(|s| managed.has(s.domain())) {
            match s.intents(&ctx) {
                Ok(mut i) => intents.append(&mut i),
                Err(e) => errors.push(format!("{:?}: {e:#}", s.domain())),
            }
        }
        let reg_path = self.registry_path(det.def.id);
        let mut reg = Registry::load(&reg_path);
        let running = self.is_running.clone();
        let is_running = move |p: &Path| running(p);
        let mut report = apply(
            det,
            &intents,
            &mut reg,
            &ApplyOpts {
                dry_run,
                is_running: &is_running,
                env: &gu_emu::RealDirs,
                now: gu_core::time::now(),
            },
        );
        report.errors.extend(errors);
        if !dry_run && report.refused.is_none() {
            if let Err(e) = skip_assistant(det, &gu_emu::RealDirs) {
                report.errors.push(e);
            }
            #[cfg(target_os = "macos")]
            if det.def.id == "sameboy" {
                answer_sameboy();
            }
        }
        if !managed.asked {
            report.ask = Some(det.def.id.to_string());
        }
        if !dry_run && !report.written.is_empty() {
            if let Err(e) = reg.save(&reg_path) {
                report.errors.push(format!("{}: {e}", reg_path.display()));
            }
        }
        report
    }

    /// Android: applies the enabled domains to an emulator whose configuration GameUnite may
    /// write in the shared folder `config_root` (chosen with the Storage Access Framework;
    /// A2.4 provides it). `None` for an unknown emulator or one whose settings are private:
    /// the Emulators screen shows the manual checklist instead.
    pub fn run_android(
        &self,
        def_id: &str,
        config_root: &Path,
        system: &str,
        game_path: &Path,
        game_id: gu_core::GameId,
    ) -> Option<Report> {
        let def = gu_emu::by_id(def_id)?;
        if !def.android_config.is_writable() {
            return None;
        }
        let det = Detected {
            def,
            exe: PathBuf::from(def_id),
            layout: gu_emu::Layout::Installed,
            root: config_root.to_path_buf(),
            xdg: false,
        };
        Some(self.run_detected(&det, system, game_path, game_id, false))
    }

    /// `--release`: finds the emulator's executable among the default programs of the systems.
    pub fn release(&self, id: &str, domain: Option<Domain>, exe: &Path) -> anyhow::Result<Report> {
        let det = detect(exe, &gu_emu::RealDirs)
            .filter(|d| d.def.id == id)
            .ok_or_else(|| anyhow::anyhow!("{id} not found at {}", exe.display()))?;
        let reg_path = self.registry_path(id);
        let mut reg = Registry::load(&reg_path);
        let running = self.is_running.clone();
        let is_running = move |p: &Path| running(p);
        let r = gu_emu::release(
            &det,
            &mut reg,
            domain,
            &ApplyOpts {
                dry_run: false,
                is_running: &is_running,
                env: &gu_emu::RealDirs,
                now: gu_core::time::now(),
            },
        );
        reg.save(&reg_path)?;
        Ok(r)
    }
}

/// Answers what the emulator would ask on top of the game the first time it opens, when it has no
/// answer yet: its settings are otherwise left as they are.
fn skip_assistant(det: &Detected, env: &dyn gu_emu::DirEnv) -> Result<(), String> {
    let Some(first) = gu_emu::first_start(det.def.id) else {
        return Ok(());
    };
    let (Some(path), Some(file)) = (
        det.file_path_for(first.role, None, env),
        det.def.files.iter().find(|f| f.role == first.role),
    ) else {
        return Ok(());
    };
    let told = |e: String| format!("{}: {e}", path.display());
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => first.empty.to_string(),
        Err(e) => return Err(told(e.to_string())),
    };
    let mut doc = gu_emu::doc::open(file.format, &text).map_err(|e| told(e.to_string()))?;
    let key = gu_emu::KeyPath::new(first.key);
    if doc.get(&key).is_none() {
        doc.set(&key, &gu_emu::Value::Str(first.value.into()))
            .map_err(|e| told(e.to_string()))?;
    } else if path.exists() {
        return Ok(());
    }
    gu_emu::apply::write_atomic(&path, &doc.render()).map_err(|e| told(e.to_string()))
}

/// SameBoy for Mac asks about updates on top of its first game, and keeps the answer in the
/// system's preferences. GameUnite updates it.
#[cfg(target_os = "macos")]
fn answer_sameboy() {
    let defaults = |args: &[&str]| {
        std::process::Command::new("/usr/bin/defaults")
            .args(args)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    const APP: &str = "com.github.liji32.sameboy";
    const ASKED: &str = "GBAskedAutoUpdates";
    if !defaults(&["read", APP, ASKED]) && !defaults(&["write", APP, ASKED, "-bool", "true"]) {
        tracing::warn!("SameBoy will ask about updates");
    }
}

/// Text of a report for the command line.
pub fn report_text(r: &Report) -> String {
    let mut s = String::new();
    if let Some(why) = &r.refused {
        s.push_str(&format!("refused: {why}\n"));
    }
    for c in &r.written {
        s.push_str(&format!(
            "write {} › {}: {} → {}  ({})\n",
            c.role,
            c.key,
            c.from.as_deref().unwrap_or("∅"),
            c.to.as_deref().unwrap_or("∅"),
            c.reason
        ));
    }
    for c in &r.by_hand {
        s.push_str(&format!(
            "by hand {} › {}: kept {}\n",
            c.role,
            c.key,
            c.from.as_deref().unwrap_or("∅")
        ));
    }
    for e in &r.errors {
        s.push_str(&format!("error: {e}\n"));
    }
    s.push_str(&format!("{} unchanged\n", r.unchanged));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_emu::{KeyPath, Value};

    #[test]
    fn the_same_exe_ignores_case_and_separators() {
        assert!(same_exe(
            Path::new("C:/Emu/PCSX2/pcsx2-qt.exe"),
            Path::new(r"c:\emu\pcsx2\PCSX2-QT.EXE")
        ));
        assert!(!same_exe(
            Path::new(r"C:\Emu\a.exe"),
            Path::new(r"C:\Emu\b.exe")
        ));
    }

    struct Scale;
    impl IntentSource for Scale {
        fn domain(&self) -> Domain {
            Domain::Quality
        }
        fn intents(&self, _: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
            Ok(vec![Intent::new(
                "main",
                KeyPath::new(&["EmuCore/GS", "upscale_multiplier"]),
                Value::Int(6),
                Domain::Quality,
                "test",
            )])
        }
    }

    fn pcsx2(dir: &Path) -> std::path::PathBuf {
        let exe = dir.join("emu").join("pcsx2-qt.exe");
        std::fs::create_dir_all(exe.parent().unwrap().join("inis")).unwrap();
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(exe.parent().unwrap().join("portable.ini"), b"").unwrap();
        std::fs::write(
            exe.parent().unwrap().join("inis").join("PCSX2.ini"),
            "[EmuCore/GS]\nupscale_multiplier = 1\n",
        )
        .unwrap();
        exe
    }

    fn preparer(dir: &Path, state: EmuState) -> Preparer {
        let p = Preparer::new(
            dir.join("cfg"),
            vec![Arc::new(Scale)],
            Arc::new(|_: &Path| false),
        );
        p.save_state(&state).unwrap();
        p
    }

    #[test]
    fn a_disabled_domain_writes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let exe = pcsx2(t.path());
        let p = preparer(t.path(), EmuState::default());
        let r = p.run(&exe, "ps2", Path::new("g.iso"), 1, false).unwrap();
        assert!(r.written.is_empty());
    }

    #[test]
    fn an_enabled_domain_writes_and_keeps_its_registry() {
        let t = tempfile::tempdir().unwrap();
        let exe = pcsx2(t.path());
        let mut s = EmuState::default();
        s.emulators.insert(
            "pcsx2".into(),
            Managed {
                quality: true,
                ..Managed::default()
            },
        );
        let p = preparer(t.path(), s);
        let r = p.run(&exe, "ps2", Path::new("g.iso"), 1, false).unwrap();
        assert_eq!(r.written.len(), 1);
        let reg = gu_emu::Registry::load(&t.path().join("cfg").join("pcsx2").join("registre.json"));
        assert!(!reg.is_empty());
    }

    /// `(settings file, detected emulator)` in a folder of its own.
    fn alone(t: &Path, exe: &str, env: &dyn gu_emu::DirEnv) -> (Detected, PathBuf) {
        let exe = t.join(exe);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        let det = detect(&exe, env).unwrap();
        let role = gu_emu::first_start(det.def.id).unwrap().role;
        let path = det.file_path_for(role, None, env).unwrap();
        (det, path)
    }

    #[test]
    fn the_first_start_opens_the_game_and_asks_nothing() {
        for (exe, said) in [
            ("cemu/Cemu.exe", "<macos_disclaimer>true</macos_disclaimer>"),
            ("scummvm/scummvm.exe", "[scummvm]\nupdates_check=0"),
            (
                "openmsx/openmsx.exe",
                "[openmsx][machine]\nshowQuickSetupEditor=0",
            ),
        ] {
            let t = tempfile::tempdir().unwrap();
            let env = gu_emu::SandboxDirs::windows(t.path());
            let (det, path) = alone(t.path(), exe, &env);
            skip_assistant(&det, &env).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(said), "{exe}: {text}");
        }
    }

    #[test]
    fn what_the_player_answered_stays() {
        let t = tempfile::tempdir().unwrap();
        let env = gu_emu::SandboxDirs::windows(t.path());
        let (det, path) = alone(t.path(), "scummvm/scummvm.exe", &env);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let kept = "[scummvm]\nupdates_check=604800\ngfx_mode=opengl\n";
        std::fs::write(&path, kept).unwrap();
        skip_assistant(&det, &env).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), kept);
        std::fs::write(&path, "[scummvm]\ngfx_mode=opengl\n").unwrap();
        skip_assistant(&det, &env).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("gfx_mode=opengl") && text.contains("updates_check=0"));
    }

    #[test]
    fn unknown_emulators_are_skipped() {
        let t = tempfile::tempdir().unwrap();
        let p = preparer(t.path(), EmuState::default());
        assert!(p
            .run(
                Path::new(r"C:\x\snes9x.exe"),
                "snes",
                Path::new("g"),
                1,
                false
            )
            .is_none());
    }

    #[test]
    fn an_unasked_emulator_is_reported_once() {
        let t = tempfile::tempdir().unwrap();
        let exe = pcsx2(t.path());
        let mut s = EmuState::default();
        s.emulators.insert(
            "pcsx2".into(),
            Managed {
                quality: true,
                ..Managed::default()
            },
        );
        let p = preparer(t.path(), s);
        let r = p.run(&exe, "ps2", Path::new("g.iso"), 1, false).unwrap();
        assert_eq!(r.ask.as_deref(), Some("pcsx2"));
        p.mark_asked("pcsx2");
        let r = p.run(&exe, "ps2", Path::new("g.iso"), 1, false).unwrap();
        assert_eq!(r.ask, None);
        let m = &p.state().emulators["pcsx2"];
        assert!(m.asked);
        assert!(m.quality, "other flags are kept");
    }

    struct RetroArchKey;
    impl IntentSource for RetroArchKey {
        fn domain(&self) -> Domain {
            Domain::Quality
        }
        fn intents(&self, _: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
            Ok(vec![Intent::new(
                "main",
                KeyPath::new(&["video_vsync"]),
                Value::Bool(true),
                Domain::Quality,
                "test",
            )])
        }
    }

    fn android_preparer(dir: &Path, id: &str) -> Preparer {
        let mut s = EmuState::default();
        s.emulators.insert(
            id.into(),
            Managed {
                quality: true,
                ..Managed::default()
            },
        );
        let p = Preparer::new(
            dir.join("cfg"),
            vec![Arc::new(RetroArchKey)],
            Arc::new(|_: &Path| false),
        );
        p.save_state(&s).unwrap();
        p
    }

    #[test]
    fn android_writes_the_shared_configuration_of_a_writable_emulator() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("shared");
        std::fs::create_dir_all(&root).unwrap();
        let p = android_preparer(t.path(), "retroarch");
        let r = p
            .run_android("retroarch", &root, "snes", Path::new("g.sfc"), 1)
            .expect("RetroArch keeps its configuration in shared storage");
        assert_eq!(r.written.len(), 1, "{r:?}");
        let cfg = std::fs::read_to_string(root.join("retroarch.cfg")).unwrap();
        assert!(cfg.contains("video_vsync = \"true\""), "{cfg}");
    }

    #[test]
    fn android_leaves_a_manual_emulator_folder_untouched() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("shared");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("sentinel"), b"keep").unwrap();
        let p = android_preparer(t.path(), "dolphin");
        assert!(p
            .run_android("dolphin", &root, "gc", Path::new("g.iso"), 1)
            .is_none());
        let names: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("sentinel")]);
    }

    #[test]
    fn android_skips_unknown_emulators() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("shared");
        std::fs::create_dir_all(&root).unwrap();
        let p = android_preparer(t.path(), "nope");
        assert!(p
            .run_android("nope", &root, "snes", Path::new("g.sfc"), 1)
            .is_none());
        assert!(std::fs::read_dir(&root).unwrap().next().is_none());
    }

    #[test]
    fn every_emulator_with_a_window_rule_is_known() {
        for exe in [
            "retroarch",
            "dolphin",
            "pcsx2-qt",
            "duckstation-qt",
            "PPSSPPWindows64",
            "eden",
            "azahar",
            "cemu",
            "rpcs3",
            "xemu",
            "xenia_canary",
            "ryujinx",
            "vita3k",
            "mame",
            "melonDS",
            "ares",
            "mGBA",
            "Stella",
            "sameboy",
            "openmsx",
            "scummvm",
        ] {
            let p = PathBuf::from(format!("{exe}.exe"));
            assert!(gu_launcher::window::knows(&p), "window table: {exe}");
            assert!(gu_emu::identify(&p).is_some(), "gu-emu: {exe}");
        }
        // The executables inside the macOS bundles.
        for exe in [
            "RetroArch.app/Contents/MacOS/RetroArch",
            "Dolphin.app/Contents/MacOS/Dolphin",
            "PCSX2.app/Contents/MacOS/PCSX2",
            "PPSSPPSDL.app/Contents/MacOS/PPSSPPSDL",
            "Eden.app/Contents/MacOS/eden",
            "Azahar.app/Contents/MacOS/azahar",
            "Cemu.app/Contents/MacOS/Cemu",
            "melonDS.app/Contents/MacOS/melonDS",
            "ares.app/Contents/MacOS/ares",
            "mGBA.app/Contents/MacOS/mGBA",
            "Stella.app/Contents/MacOS/Stella",
            "SameBoy.app/Contents/MacOS/SameBoy",
            "openMSX.app/Contents/MacOS/openmsx",
            "ScummVM.app/Contents/MacOS/scummvm",
        ] {
            let p = Path::new("/Applications").join(exe);
            assert!(gu_launcher::window::knows(&p), "window table: {exe}");
            assert!(gu_emu::identify(&p).is_some(), "gu-emu: {exe}");
        }
    }
}
