use super::*;
use crate::{parse_exec_uri, pe, shortcut};

fn exe(path: &Path, window: bool, product: Option<&str>, size: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, pe::sample(window, product, size)).unwrap();
}

fn file(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "x").unwrap();
}

fn link(at: &Path, target: &Path, args: &str, dir: &Path) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    let b = shortcut::sample(&target.to_string_lossy(), args, &dir.to_string_lossy());
    std::fs::write(at, b).unwrap();
}

fn store_game(name: &str, dir: Option<PathBuf>) -> PcGame {
    PcGame {
        store: Store::Epic,
        id: name.into(),
        name: name.into(),
        installed: dir.is_some(),
        install_dir: dir,
        launch_uri: String::new(),
        install_uri: None,
        playtime_s: None,
        last_played: None,
        images: Vec::new(),
        meta: None,
    }
}

fn emulator(p: &Path) -> bool {
    file_name(p).to_lowercase().starts_with("dolphin")
}

fn find(places: &Places, games: &[PcGame], skip: &[PathBuf], host: Host) -> Vec<PcGame> {
    let known = Known {
        games,
        skip,
        is_emulator: &emulator,
    };
    local_games(places, &known, host)
}

fn names(games: &[PcGame]) -> Vec<&str> {
    let mut v: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
    v.sort();
    v
}

fn program(g: &PcGame) -> PathBuf {
    parse_exec_uri(&g.launch_uri).unwrap().program
}

#[test]
fn a_games_folder_gives_its_games_and_nothing_else() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("Games");
    // An engine's library, setups and tools beside the game.
    let sekiro = d.join("Sekiro - Shadows Die Twice");
    exe(
        &sekiro.join("sekiro.exe"),
        true,
        Some("Sekiro™: Shadows Die Twice"),
        0,
    );
    exe(&sekiro.join("unins000.exe"), true, None, 0);
    exe(&sekiro.join("_Redist/vcredist_x64.exe"), true, None, 0);
    exe(
        &sekiro.join("Artwork/DigitalArtwork_MiniSoundtrack.exe"),
        true,
        None,
        0,
    );
    file(&sekiro.join("steam_api64.dll"));
    // Unreal: the program at the top starts the one below.
    let jump = d.join("JUMP FORCE");
    exe(
        &jump.join("JUMP_FORCE.exe"),
        true,
        Some("BootstrapPackagedGame"),
        0,
    );
    exe(
        &jump.join("JUMP_FORCE/Binaries/Win64/JUMP_FORCE-Win64-Shipping.exe"),
        true,
        None,
        0,
    );
    exe(
        &jump.join("Engine/Binaries/Win64/CrashReportClient.exe"),
        true,
        None,
        0,
    );
    // No engine: the program has the folder's name.
    let sonic = d.join("UnleashedRecomp");
    exe(
        &sonic.join("UnleashedRecomp.exe"),
        true,
        Some("Unleashed Recompiled"),
        0,
    );
    // Unity, deep under a folder that only holds another one.
    exe(&d.join("Tunic/build/Tunic.exe"), true, None, 0);
    exe(
        &d.join("Tunic/build/UnityCrashHandler64.exe"),
        true,
        None,
        0,
    );
    std::fs::create_dir_all(d.join("Tunic/build/Tunic_Data")).unwrap();
    // A title with a word of the tools.
    exe(&d.join("Help Wanted/HelpWanted.exe"), true, None, 0);
    exe(
        &d.join("Crash Bandicoot 4/CrashBandicoot4.exe"),
        true,
        None,
        0,
    );
    // Not games: command-line tools, textures, an emulator, a store's own game.
    exe(
        &d.join("3ds-tools/ctrtool.exe"),
        false,
        Some("Project_CTR"),
        0,
    );
    exe(&d.join("Hacks/RcmGui.exe"), true, None, 0);
    file(&d.join("n64-textures/a.png"));
    exe(&d.join("Dolphin/Dolphin.exe"), true, None, 0);
    exe(&d.join("Anno 1800/Bin/Win64/Anno1800.exe"), true, None, 0);
    file(&d.join("Anno 1800/uplay_install.state"));
    std::fs::create_dir_all(d.join("Epic")).unwrap();
    exe(&d.join("console/game_master.exe"), true, None, 0);
    file(&d.join("console/gameos.xvd"));
    exe(
        &d.join("Copy/GTA/game_master.exe"),
        true,
        None,
        21 * 1024 * 1024,
    );
    file(&d.join("Copy/GTA/gameos.xvd"));
    exe(&d.join("roms/windows/Thing/Thing.exe"), true, None, 0);

    let places = Places {
        games: vec![d.clone()],
        ..Places::default()
    };
    let games = find(&places, &[], &[], Host::Windows);
    assert_eq!(
        names(&games),
        [
            "Crash Bandicoot 4",
            "Help Wanted",
            "JUMP FORCE",
            "Sekiro: Shadows Die Twice",
            "Tunic",
            "Unleashed Recompiled",
        ]
    );
    let get = |id: &str| games.iter().find(|g| g.id == id).unwrap();
    assert_eq!(get("jump-force").key(), "local:jump-force");
    assert_eq!(program(get("jump-force")), jump.join("JUMP_FORCE.exe"));
    assert_eq!(
        program(get("sekiro-shadows-die-twice")),
        sekiro.join("sekiro.exe")
    );
    assert_eq!(program(get("tunic")), d.join("Tunic/build/Tunic.exe"));
    assert_eq!(get("tunic").install_dir, Some(d.join("Tunic")));
    // The same folder read again gives the same games.
    let again = find(&places, &[], &[], Host::Windows);
    assert_eq!(games, again);
}

#[test]
fn the_right_program_among_several() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("Jeux");
    let tlou = d.join("The Last of Us Part I");
    let big = 21 * 1024 * 1024;
    exe(
        &tlou.join("tlou-i.exe"),
        true,
        Some("The Last of Us™ Part I"),
        big,
    );
    exe(
        &tlou.join("tlou-i-l.exe"),
        true,
        Some("The Last of Us™ Part I"),
        big,
    );
    exe(&tlou.join("launcher.exe"), false, None, 0);
    exe(&tlou.join("crs-video.exe"), true, Some("crs-video"), 0);
    let yakuza = d.join("Yakuza 0 Directors Cut");
    exe(&yakuza.join("runtime/media/startup.exe"), true, None, 0);
    exe(
        &yakuza.join("runtime/media/yakuza0_dc.exe"),
        true,
        Some("Yakuza 0 Director's Cut"),
        big,
    );
    exe(
        &d.join("Hollow.Knight.v1.5.78/hollow_knight.exe"),
        true,
        None,
        0,
    );
    exe(
        &d.join("KCD/Bin/Win64/KingdomCome.exe"),
        true,
        Some("KCD"),
        big,
    );
    let games = find(
        &Places {
            games: vec![d.clone()],
            ..Places::default()
        },
        &[],
        &[],
        Host::Windows,
    );
    assert_eq!(
        names(&games),
        [
            "Hollow Knight",
            "KCD",
            "The Last of Us Part I",
            "Yakuza 0 Director's Cut"
        ]
    );
    let get = |id: &str| games.iter().find(|g| g.id == id).unwrap();
    assert_eq!(
        program(get("the-last-of-us-part-i")),
        tlou.join("tlou-i.exe")
    );
    assert_eq!(
        program(get("yakuza-0-directors-cut")),
        yakuza.join("runtime/media/yakuza0_dc.exe")
    );
}

#[test]
fn a_shortcut_knows_how_to_start_its_game() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("Games");
    let desktop = tmp.path().join("Desktop");
    let menu = tmp.path().join("Programs");
    let tlou = d.join("The Last of Us Part I");
    exe(
        &tlou.join("tlou-i.exe"),
        true,
        Some("The Last of Us™ Part I"),
        0,
    );
    exe(&tlou.join("launcher.exe"), false, None, 0);
    exe(&tlou.join("unins000.exe"), true, None, 0);
    let args = "service steam";
    let name = "The Last of Us Part I";
    link(
        &desktop.join(format!("Jeux/{name}.lnk")),
        &tlou.join("launcher.exe"),
        args,
        &tlou,
    );
    link(
        &menu.join(format!("{name}/{name}.lnk")),
        &tlou.join("launcher.exe"),
        args,
        &tlou,
    );
    link(
        &menu.join(format!("{name}/Uninstall {name}.lnk")),
        &tlou.join("unins000.exe"),
        "",
        &tlou,
    );
    // The starter has no name of its own: the game beside it writes its title best.
    let yakuza = d.join("Yakuza 0 Directors Cut");
    let title = Some("Yakuza 0 Director's Cut");
    exe(&yakuza.join("media/yakuza0_dc.exe"), true, title, 0);
    exe(&yakuza.join("media/startup.exe"), true, Some("Startup"), 0);
    link(
        &desktop.join("Yakuza 0 Directors Cut.lnk"),
        &yakuza.join("media/startup.exe"),
        "",
        &yakuza.join("media"),
    );
    // A script that starts a game with its options, beside a launcher that is not one.
    let vodka = d.join("VODKA");
    file(&vodka.join("play-gta6.bat"));
    exe(&vodka.join("vodka-launcher.exe"), true, Some("VODKA"), 0);
    link(
        &desktop.join("GTA 6 (VODKA).lnk"),
        &vodka.join("play-gta6.bat"),
        "",
        &vodka,
    );
    link(
        &desktop.join("VODKA.lnk"),
        &vodka.join("vodka-launcher.exe"),
        "",
        &vodka,
    );
    // In a folder for games, any program is one; elsewhere it needs a sign.
    let other = tmp.path().join("Other");
    exe(&other.join("Old/old.exe"), true, None, 0);
    exe(&other.join("Paint/paint.exe"), true, None, 0);
    exe(&other.join("Unity/Unity.exe"), true, None, 0);
    file(&other.join("Unity/UnityPlayer.dll"));
    exe(&other.join("Emu/Dolphin.exe"), true, None, 0);
    link(
        &desktop.join("Jeux/Old Game.lnk"),
        &other.join("Old/old.exe"),
        "",
        &other,
    );
    link(
        &desktop.join("Paint.lnk"),
        &other.join("Paint/paint.exe"),
        "",
        &other,
    );
    link(
        &desktop.join("Unity.lnk"),
        &other.join("Unity/Unity.exe"),
        "",
        &other,
    );
    link(
        &desktop.join("Jeux/F-Zero GX.lnk"),
        &other.join("Emu/Dolphin.exe"),
        "-e a",
        &other,
    );
    link(
        &desktop.join("Jeux/Gone.lnk"),
        &other.join("Gone/gone.exe"),
        "",
        &other,
    );

    let places = Places {
        games: vec![d],
        shortcuts: vec![desktop, menu],
        ..Places::default()
    };
    let games = find(&places, &[], &[], Host::Windows);
    assert_eq!(
        names(&games),
        [
            "GTA 6 (VODKA)",
            "Old Game",
            "The Last of Us Part I",
            "Unity",
            "Yakuza 0 Director's Cut"
        ]
    );
    let get = |id: &str| games.iter().find(|g| g.id == id).unwrap();
    let e = parse_exec_uri(&get("the-last-of-us-part-i").launch_uri).unwrap();
    assert_eq!(e.program, tlou.join("launcher.exe"));
    assert_eq!(e.args, ["service", "steam"]);
    assert_eq!(program(get("vodka")), vodka.join("play-gta6.bat"));
    let e = parse_exec_uri(&get("old-game").launch_uri).unwrap();
    assert_eq!(e.dir, Some(other), "the folder the shortcut starts in");
}

#[test]
fn a_store_game_is_not_listed_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("Games");
    exe(&d.join("NBA2K21/NBA2K21.exe"), true, None, 0);
    exe(&d.join("Miles Morales/MilesMorales.exe"), true, None, 0);
    exe(&d.join("Hades/Hades.exe"), true, None, 0);
    exe(&d.join("Ankama/Dofus-dofus3/Dofus.exe"), true, None, 0);
    exe(&d.join("Skipped/Skipped.exe"), true, None, 0);
    let known = [
        store_game("NBA 2K21", Some(d.join("NBA2K21"))),
        store_game("Miles Morales", Some(tmp.path().join("elsewhere"))),
        store_game("Hades", None),
        store_game("Dofus 3.0", Some(d.join("Ankama/Dofus-dofus3"))),
        // A store that says its game is the whole folder takes nothing away.
        store_game("Odd", Some(d.clone())),
    ];
    let places = Places {
        games: vec![d.clone()],
        ..Places::default()
    };
    let games = find(&places, &known, &[d.join("Skipped")], Host::Windows);
    assert_eq!(names(&games), ["Hades"], "owned but installed here by hand");
}

#[test]
fn shelves_are_opened_and_other_folders_need_a_sign() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("Games");
    exe(&d.join("GOG/Moonlighter/Moonlighter.exe"), true, None, 0);
    exe(&d.join("RPG/Tyranny/Tyranny.exe"), true, None, 0);
    exe(&d.join("RPG/Pillars/Pillars.exe"), true, None, 0);
    let shared = tmp.path().join("Library");
    exe(&shared.join("Plain/Plain.exe"), true, None, 0);
    exe(&shared.join("Engine Game/Game.exe"), true, None, 0);
    file(&shared.join("Engine Game/EOSSDK-Win64-Shipping.dll"));
    let installs = tmp.path().join("Programs");
    exe(&installs.join("App/App.exe"), true, None, 0);
    exe(&installs.join("Celeste/Celeste.exe"), true, None, 0);
    file(&installs.join("Celeste/steam_api.dll"));
    // Stores and their launchers ship the same libraries as games.
    for (dir, program) in [
        ("REDlauncher", "REDlauncher"),
        ("Ubisoft Game Launcher", "UbisoftExtension"),
        ("Rockstar", "Launcher"),
    ] {
        exe(
            &installs.join(format!("{dir}/{program}.exe")),
            true,
            None,
            0,
        );
        file(&installs.join(format!("{dir}/steam_api64.dll")));
    }
    let places = Places {
        games: vec![d],
        shared: vec![shared],
        installs: vec![
            ("App 1.0".into(), installs.join("App")),
            ("Celeste".into(), installs.join("Celeste")),
            ("REDlauncher".into(), installs.join("REDlauncher")),
            (
                "Ubisoft Connect".into(),
                installs.join("Ubisoft Game Launcher"),
            ),
            ("Rockstar Games Launcher".into(), installs.join("Rockstar")),
        ],
        ..Places::default()
    };
    let games = find(&places, &[], &[], Host::Windows);
    assert_eq!(
        names(&games),
        [
            "Celeste",
            "Engine Game",
            "Moonlighter",
            "Pillars",
            "Tyranny"
        ]
    );
}

#[test]
fn mac_applications_filed_under_games() {
    let tmp = tempfile::tempdir().unwrap();
    let apps = tmp.path().join("Applications");
    let app = |path: &str, category: &str| {
        let c = apps.join(path).join("Contents");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(
            c.join("Info.plist"),
            format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
                 <key>LSApplicationCategoryType</key><string>{category}</string></dict></plist>"
            ),
        )
        .unwrap();
    };
    app(
        "Stardew Valley.app",
        "public.app-category.role-playing-games",
    );
    app("Folder/Hades.app", "public.app-category.games");
    app("Unity Game.app", "");
    std::fs::create_dir_all(apps.join("Unity Game.app/Contents/Frameworks/UnityPlayer.dylib"))
        .unwrap();
    app("Dolphin.app", "public.app-category.games");
    app("Moonlight.app", "public.app-category.games");
    app("GameUnite.app", "public.app-category.games");
    app("Epic Games.app", "public.app-category.games");
    app("Safari.app", "public.app-category.productivity");
    app("Ankama/Dofus.app", "public.app-category.games");
    file(&apps.join("Ankama/zaap.yml"));
    let pad = apps.join("Pad Game.app/Wrapper");
    std::fs::create_dir_all(&pad).unwrap();
    std::fs::write(
        pad.join("iTunesMetadata.plist"),
        "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
         <key>genreId</key><integer>6014</integer></dict></plist>",
    )
    .unwrap();
    let places = Places {
        apps: vec![apps.clone()],
        ..Places::default()
    };
    let games = find(&places, &[], &[], Host::Mac);
    assert_eq!(
        names(&games),
        ["Hades", "Pad Game", "Stardew Valley", "Unity Game"]
    );
    let hades = games.iter().find(|g| g.id == "hades").unwrap();
    assert_eq!(program(hades), apps.join("Folder/Hades.app"));
}

#[test]
fn linux_menu_entries_and_games_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let menu = tmp.path().join("applications");
    std::fs::create_dir_all(&menu).unwrap();
    let entry = |file: &str, name: &str, exec: &str, more: &str| {
        std::fs::write(
            menu.join(format!("{file}.desktop")),
            format!(
                "# made by a package\n[Desktop Entry]\nType=Application\nName={name}\n\
                 Exec={exec}\n{more}\n[Desktop Action x]\nExec=other\n"
            ),
        )
        .unwrap();
    };
    let game = "Categories=Game;ActionGame;";
    entry("supertux2", "SuperTux 2", "supertux2 %U", game);
    entry(
        "net.minetest.Minetest",
        "Luanti",
        "/usr/bin/flatpak run --branch=stable net.minetest.Minetest",
        game,
    );
    entry("hades", "Hades", "steam steam://rungameid/1145360", game);
    entry(
        "steam",
        "Steam",
        "/usr/bin/steam %U",
        "Categories=Network;Game;",
    );
    entry(
        "heroic",
        "Heroic",
        "flatpak run com.heroicgameslauncher.heroic",
        game,
    );
    entry(
        "dolphin",
        "Dolphin Emulator",
        "dolphin-emu",
        "Categories=Game;Emulator;",
    );
    entry("dolphin2", "Other", "dolphin-emu", game);
    entry(
        "hidden",
        "Hidden",
        "hidden",
        "Categories=Game;\nNoDisplay=true",
    );
    entry("gimp", "GIMP", "gimp", "Categories=Graphics;");
    let d = tmp.path().join("Games");
    file(&d.join("Tunic/Tunic.x86_64"));
    file(&d.join("Owlboy/start.sh"));
    file(&d.join("Owlboy/gameinfo"));
    file(&d.join("Windows Game/game.exe"));
    let places = Places {
        games: vec![d],
        menus: vec![menu],
        ..Places::default()
    };
    let games = find(&places, &[], &[], Host::Linux);
    assert_eq!(names(&games), ["Luanti", "Owlboy", "SuperTux 2", "Tunic"]);
    let luanti = games.iter().find(|g| g.name == "Luanti").unwrap();
    let e = parse_exec_uri(&luanti.launch_uri).unwrap();
    assert_eq!(e.program, Path::new("/usr/bin/flatpak"));
    assert_eq!(e.args, ["run", "--branch=stable", "net.minetest.Minetest"]);
}

#[test]
fn names_read_from_folders() {
    for (folder, product, name) in [
        (
            "The Last of Us Part I",
            Some("The Last of Us™ Part I"),
            "The Last of Us Part I",
        ),
        ("GTAVEnhanced", Some("Grand Theft Auto V"), "GTAV Enhanced"),
        ("HogwartsLegacy", None, "Hogwarts Legacy"),
        ("NBA2K21", None, "NBA2K21"),
        ("Hollow.Knight.v1.5.78.11833", None, "Hollow Knight"),
        ("Cuphead [FitGirl Repack]", None, "Cuphead"),
        ("Terraria v1.4 build 12", None, "Terraria"),
        ("Trackmania", Some("TrackmaniaUplay"), "TrackmaniaUplay"),
        ("Anno 1800", Some("Anno"), "Anno 1800"),
        ("V Rising", None, "V Rising"),
    ] {
        assert_eq!(best_name(folder, product), name, "{folder}");
    }
    assert!(is_games_name("Jeux vidéo") && is_games_name("PC Games"));
    assert!(!is_games_name("My Games Saves") && !is_games_name("Riot Games"));
}

#[test]
#[ignore = "reads this machine's games"]
fn real_machine() {
    let all = crate::PcSources {
        ankama: true,
        steam: true,
        epic: true,
        ..Default::default()
    };
    let started = std::time::Instant::now();
    let stores = crate::detect_all(all, &[]);
    let places = crate::platform::local_places(&stores);
    let games = find(&places, &stores, &[], Host::current());
    println!("{:?}, {places:#?}", started.elapsed());
    for g in stores.iter().filter(|g| g.installed).chain(&games) {
        println!("{} | {} | {}", g.key(), g.name, g.launch_uri);
    }
}
