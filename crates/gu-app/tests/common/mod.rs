#![allow(dead_code)]
#![allow(clippy::unwrap_used)] // The helpers of the tests, as the tests.

use gu_app::pipeline::{build_batch, load_sources, Sources};
use gu_app::settings::{PcGamesSettings, Settings};
use gu_core::{AppPaths, GameId};
use gu_library::Library;
use std::sync::Mutex;

pub struct Fake {
    pub tmp: tempfile::TempDir,
    pub settings: Settings,
    pub paths: AppPaths,
    pub src: Sources,
    pub lib: Mutex<Library>,
}

impl Fake {
    pub fn id(&self, path: &str) -> GameId {
        self.lib
            .lock()
            .unwrap()
            .game_id("test", path)
            .unwrap()
            .unwrap()
    }

    pub fn script(&self, rel: &str, text: &str) {
        let p = self.paths.scripts_dir().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

/// `command`: the `Shell` command of the `test` system.
pub fn fake_esde(command: &str) -> Fake {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    let sysdir = app.join("resources/systems/windows");
    std::fs::create_dir_all(&sysdir).unwrap();
    std::fs::write(app.join("ES-DE.exe"), "").unwrap();
    let systems_xml = format!(
        r#"<?xml version="1.0"?>
<systemList><system><name>test</name><fullname>Test System</fullname><path>%ROMPATH%\test</path>
<extension>.txt .m3u</extension>
<command label="Shell">{command}</command>
<command label="Missing">%EMULATOR_NOPE% %ROM%</command>
<platform>test</platform><theme>test</theme></system></systemList>"#
    );
    std::fs::write(sysdir.join("es_systems.xml"), &systems_xml).unwrap();
    std::fs::write(
        sysdir.join("es_find_rules.xml"),
        r#"<?xml version="1.0"?><ruleList><emulator name="OS-SHELL"><rule type="systempath"><entry>cmd.exe</entry></rule></emulator></ruleList>"#,
    )
    .unwrap();
    let data = tmp.path().join("ES-DE");
    std::fs::create_dir_all(data.join("gamelists")).unwrap();
    // S0 replaces ES-DE's bundled systems with the catalog: the fixture's system is custom.
    std::fs::create_dir_all(data.join("custom_systems")).unwrap();
    std::fs::write(data.join("custom_systems/es_systems.xml"), &systems_xml).unwrap();
    let roms = tmp.path().join("roms/test");
    std::fs::create_dir_all(roms.join("discs")).unwrap();
    std::fs::write(roms.join("Game.txt"), "game").unwrap();
    std::fs::write(
        roms.join("Multi.m3u"),
        "discs/Multi (Disc 1).txt\ndiscs/Multi (Disc 2).txt\n",
    )
    .unwrap();
    std::fs::write(roms.join("discs/Multi (Disc 1).txt"), "game").unwrap();
    std::fs::write(roms.join("discs/Multi (Disc 2).txt"), "game").unwrap();
    let settings = Settings {
        esde_data_dir: Some(data),
        esde_install_dir: Some(app),
        rom_dir: Some(tmp.path().join("roms")),
        pc_games: PcGamesSettings {
            steam: false,
            epic: false,
            ubisoft: false,
            gog: false,
            ea: false,
            battlenet: false,
            xbox: false,
            riot: false,
            ankama: false,
            minecraft: false,
            amazon: false,
            itch: false,
            rockstar: false,
            hoyoverse: false,
            wargaming: false,
            roblox: false,
            lutris: false,
            launchers: false,
            local: false,
            show_owned: false,
            ..PcGamesSettings::default()
        },
        ..Settings::default()
    };
    let src = load_sources(&settings, tmp.path(), &tmp.path().join("systems"));
    let (batch, _) = build_batch(&src, &[], true, &tmp.path().join("gu-media"));
    let mut lib = Library::open_in_memory().unwrap();
    lib.apply_import(&batch, 1).unwrap();
    let paths = AppPaths::portable(&tmp.path().join("gameunite"));
    Fake {
        tmp,
        settings,
        paths,
        src,
        lib: Mutex::new(lib),
    }
}
