//! The emulators GameUnite knows (spec emulation §4.3).

use crate::model::{Format, Sep};
use std::path::Path;

/// How to tell a portable install, checked in order; the first match gives the data root
/// (relative to the executable's folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    Always,
    File(&'static str),
    Dir(&'static str),
    /// Portable unless this file exists (PPSSPP's `installed.txt`).
    UnlessFile(&'static str),
}

/// What GameUnite can do about an emulator's configuration on Android (spec §7.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidConfig {
    /// The emulator reads a configuration file from shared storage and GameUnite may write it.
    /// `path` is relative to the configured folder the app is granted (A2.4 provides it).
    Writable { path: &'static str },
    /// Android keeps the settings in the app's private folder, or the emulator asks for a
    /// folder at first run: GameUnite shows what to set by hand instead.
    Manual,
}

impl AndroidConfig {
    pub fn is_writable(self) -> bool {
        matches!(self, Self::Writable { .. })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FileDef {
    pub role: &'static str,
    pub format: Format,
    /// Candidates relative to the data root; the first existing wins, else the first. `mac:`: its
    /// name on a Mac, the others being those of Windows and Linux.
    pub rel: &'static [&'static str],
}

#[derive(Debug)]
pub struct EmulatorDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Starts of executable names, lower case.
    pub exe_starts: &'static [&'static str],
    /// ES-DE find-rule names (`es_find_rules.xml`) that point to this emulator.
    pub esde_rules: &'static [&'static str],
    /// Flathub id: its exports bin is the executable and `~/.var/app/<id>/config` its data.
    pub flatpak_id: Option<&'static str>,
    /// Data folder under `~/.config` (native or AppImage) and under the Flatpak's `config`, or
    /// `~/…` for one in the home folder.
    pub xdg_root: Option<&'static str>,
    /// `(marker, data root relative to the executable's folder)`.
    pub portable: &'static [(Marker, &'static str)],
    /// Data root of a non-portable install: `%APPDATA%`, `%LOCALAPPDATA%`, `%DOCUMENTS%`.
    pub installed: Option<&'static str>,
    /// Data root on macOS (`~` is the home folder): `~/Library/Application Support/<name>`,
    /// `~/Library/Preferences/<name>` or `~/.config/<name>` for apps that keep XDG paths.
    pub installed_macos: Option<&'static str>,
    /// True when the macOS settings live in a binary plist (NSUserDefaults): the text editors
    /// cannot read or write it, so the emulator is "configure only" until plist support lands.
    /// None of the emulators known today does; the flag lets catalogue entries say so.
    pub macos_plist: bool,
    /// Whether GameUnite can write the emulator's settings on Android (spec §7.5).
    pub android_config: AndroidConfig,
    pub files: &'static [FileDef],
}

impl EmulatorDef {
    pub fn file(&self, role: &str) -> Option<&FileDef> {
        self.files.iter().find(|f| f.role == role)
    }

    /// The emulator's macOS settings are a binary plist, which GameUnite cannot edit yet.
    pub fn configure_only_on_macos(&self) -> bool {
        self.macos_plist
    }
}

const SP: Format = Format::Ini(Sep::Spaced);
const QT: Format = Format::Ini(Sep::Tight);

pub static KNOWN: &[EmulatorDef] = &[
    EmulatorDef {
        id: "retroarch",
        name: "RetroArch",
        exe_starts: &["retroarch"],
        esde_rules: &["RETROARCH"],
        flatpak_id: Some("org.libretro.RetroArch"),
        xdg_root: Some("retroarch"),
        portable: &[(Marker::Always, "")],
        installed: None,
        // RetroArch puts retroarch.cfg and retroarch-core-options.cfg in .../RetroArch/config.
        installed_macos: Some("~/Library/Application Support/RetroArch/config"),
        macos_plist: false,
        // RetroArch accepts an alternative configuration file from shared storage; the Android
        // command passes it with %EXTRA_CONFIGFILE% (catalog/sources.toml, RetroArch docs).
        android_config: AndroidConfig::Writable {
            path: "retroarch.cfg",
        },
        files: &[
            FileDef {
                role: "main",
                format: Format::RetroArchCfg,
                rel: &["retroarch.cfg"],
            },
            FileDef {
                role: "core-options",
                format: Format::RetroArchCfg,
                rel: &["retroarch-core-options.cfg"],
            },
        ],
    },
    EmulatorDef {
        id: "pcsx2",
        name: "PCSX2",
        exe_starts: &["pcsx2"],
        esde_rules: &["PCSX2"],
        flatpak_id: Some("net.pcsx2.PCSX2"),
        xdg_root: Some("PCSX2"),
        portable: &[
            (Marker::File("portable.ini"), ""),
            (Marker::File("portable.txt"), ""),
        ],
        installed: Some(r"%DOCUMENTS%\PCSX2"),
        installed_macos: Some("~/Library/Application Support/PCSX2"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: SP,
            rel: &[r"inis\PCSX2.ini"],
        }],
    },
    EmulatorDef {
        id: "duckstation",
        name: "DuckStation",
        exe_starts: &["duckstation"],
        esde_rules: &["DUCKSTATION"],
        flatpak_id: Some("org.duckstation.DuckStation"),
        xdg_root: Some("duckstation"),
        portable: &[(Marker::File("portable.txt"), "")],
        installed: Some(r"%DOCUMENTS%\DuckStation"),
        installed_macos: Some("~/Library/Application Support/DuckStation"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: SP,
            rel: &["settings.ini"],
        }],
    },
    EmulatorDef {
        id: "dolphin",
        name: "Dolphin",
        exe_starts: &["dolphin"],
        esde_rules: &["DOLPHIN"],
        flatpak_id: Some("org.DolphinEmu.dolphin-emu"),
        xdg_root: Some("dolphin-emu"),
        portable: &[
            (Marker::File("portable.txt"), "User"),
            (Marker::Dir("User"), "User"),
        ],
        installed: Some(r"%APPDATA%\Dolphin Emulator"),
        installed_macos: Some("~/Library/Application Support/Dolphin"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[
            FileDef {
                role: "main",
                format: SP,
                rel: &[r"Config\Dolphin.ini"],
            },
            FileDef {
                role: "gfx",
                format: SP,
                rel: &[r"Config\GFX.ini"],
            },
            FileDef {
                role: "gcpad",
                format: SP,
                rel: &[r"Config\GCPadNew.ini"],
            },
            FileDef {
                role: "wiimote",
                format: SP,
                rel: &[r"Config\WiimoteNew.ini"],
            },
            FileDef {
                role: "hotkeys",
                format: SP,
                rel: &[r"Config\Hotkeys.ini"],
            },
            FileDef {
                role: "cheevos",
                format: SP,
                rel: &[r"Config\RetroAchievements.ini"],
            },
            FileDef {
                role: "game",
                format: SP,
                rel: &[r"GameSettings\{GAME}.ini"],
            },
        ],
    },
    EmulatorDef {
        id: "ppsspp",
        name: "PPSSPP",
        exe_starts: &["ppsspp"],
        esde_rules: &["PPSSPP"],
        flatpak_id: Some("org.ppsspp.PPSSPP"),
        xdg_root: Some("ppsspp"),
        portable: &[(Marker::UnlessFile("installed.txt"), "memstick")],
        installed: Some(r"%DOCUMENTS%\PPSSPP"),
        // The official macOS build keeps its user data in ~/.config/ppsspp (PPSSPP docs).
        installed_macos: Some("~/.config/ppsspp"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[
            FileDef {
                role: "main",
                format: SP,
                rel: &[r"PSP\SYSTEM\ppsspp.ini"],
            },
            FileDef {
                role: "cheevos-token",
                format: Format::Whole,
                rel: &[r"PSP\SYSTEM\ppsspp_retroachievements.dat"],
            },
        ],
    },
    EmulatorDef {
        id: "azahar",
        name: "Azahar",
        exe_starts: &["azahar", "citra", "lime3ds"],
        esde_rules: &["AZAHAR", "CITRA", "LIME3DS"],
        flatpak_id: Some("org.azahar_emu.Azahar"),
        xdg_root: Some("azahar"),
        portable: &[(Marker::Dir("user"), "user")],
        installed: Some(r"%APPDATA%\Azahar"),
        installed_macos: Some("~/Library/Application Support/Azahar"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: QT,
            rel: &[r"config\qt-config.ini"],
        }],
    },
    EmulatorDef {
        id: "eden",
        name: "Eden",
        exe_starts: &["eden", "yuzu", "suyu", "citron", "sudachi", "torzu"],
        esde_rules: &["EDEN"],
        flatpak_id: Some("dev.eden_emu.eden"),
        xdg_root: Some("eden"),
        portable: &[(Marker::Dir("user"), "user")],
        installed: Some(r"%APPDATA%\eden"),
        // A yuzu fork: XDG folders on macOS too (`~/.config/eden`, logs in `~/.local/share`).
        installed_macos: Some("~/.config/eden"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: QT,
            rel: &[r"config\qt-config.ini"],
        }],
    },
    EmulatorDef {
        id: "ryujinx",
        name: "Ryujinx",
        exe_starts: &["ryujinx"],
        esde_rules: &["RYUJINX"],
        flatpak_id: None,
        xdg_root: Some("Ryujinx"),
        portable: &[(Marker::Dir("portable"), "portable")],
        installed: Some(r"%APPDATA%\Ryujinx"),
        installed_macos: Some("~/Library/Application Support/Ryujinx"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: Format::Json,
            rel: &["Config.json"],
        }],
    },
    EmulatorDef {
        id: "cemu",
        name: "Cemu",
        exe_starts: &["cemu"],
        esde_rules: &["CEMU"],
        flatpak_id: Some("info.cemu.Cemu"),
        xdg_root: Some("Cemu"),
        portable: &[
            (Marker::Dir("portable"), "portable"),
            (Marker::File("settings.xml"), ""),
        ],
        installed: Some(r"%APPDATA%\Cemu"),
        installed_macos: Some("~/Library/Application Support/Cemu"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[
            FileDef {
                role: "main",
                format: Format::Xml,
                rel: &["settings.xml"],
            },
            FileDef {
                role: "controller0",
                format: Format::Whole,
                rel: &[r"controllerProfiles\controller0.xml"],
            },
            FileDef {
                role: "controller1",
                format: Format::Whole,
                rel: &[r"controllerProfiles\controller1.xml"],
            },
            FileDef {
                role: "controller2",
                format: Format::Whole,
                rel: &[r"controllerProfiles\controller2.xml"],
            },
            FileDef {
                role: "controller3",
                format: Format::Whole,
                rel: &[r"controllerProfiles\controller3.xml"],
            },
        ],
    },
    EmulatorDef {
        id: "rpcs3",
        name: "RPCS3",
        exe_starts: &["rpcs3"],
        esde_rules: &["RPCS3"],
        flatpak_id: Some("net.rpcs3.RPCS3"),
        xdg_root: Some("rpcs3"),
        portable: &[(Marker::Always, "")],
        installed: None,
        installed_macos: Some("~/Library/Application Support/rpcs3"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[
            FileDef {
                role: "main",
                format: Format::YamlCreate,
                rel: &[r"config\config.yml", "config.yml"],
            },
            FileDef {
                role: "input",
                format: Format::YamlCreate,
                rel: &[
                    r"config\input_configs\global\Default.yml",
                    r"input_configs\global\Default.yml",
                ],
            },
            FileDef {
                role: "patches",
                format: Format::YamlCreate,
                rel: &[r"config\patch_config.yml", "patch_config.yml"],
            },
            FileDef {
                role: "patches-root",
                format: Format::YamlCreate,
                rel: &["patch_config.yml"],
            },
        ],
    },
    EmulatorDef {
        id: "xemu",
        name: "xemu",
        exe_starts: &["xemu"],
        esde_rules: &["XEMU"],
        flatpak_id: Some("app.xemu.xemu"),
        xdg_root: Some("xemu"),
        portable: &[(Marker::File("xemu.toml"), "")],
        installed: Some(r"%APPDATA%\xemu\xemu"),
        installed_macos: Some("~/Library/Application Support/xemu/xemu"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: Format::Toml,
            rel: &["xemu.toml"],
        }],
    },
    EmulatorDef {
        id: "xenia",
        name: "Xenia Canary",
        exe_starts: &["xenia"],
        esde_rules: &["XENIA"],
        flatpak_id: None,
        xdg_root: Some("xenia"),
        portable: &[(Marker::File("portable.txt"), "")],
        installed: Some(r"%DOCUMENTS%\Xenia"),
        // Xenia is DirectX/Windows only: no macOS data root.
        installed_macos: None,
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: Format::Toml,
            rel: &["xenia-canary.config.toml", "xenia.config.toml"],
        }],
    },
    EmulatorDef {
        id: "melonds",
        name: "melonDS",
        exe_starts: &["melonds"],
        esde_rules: &["MELONDS"],
        flatpak_id: Some("net.kuribo64.melonDS"),
        xdg_root: Some("melonDS"),
        portable: &[(Marker::Always, "")],
        installed: None,
        // Qt's ConfigLocation is ~/Library/Preferences on macOS; melonDS.toml lives there.
        installed_macos: Some("~/Library/Preferences/melonDS"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: Format::Toml,
            rel: &["melonDS.toml"],
        }],
    },
    EmulatorDef {
        id: "flycast",
        name: "Flycast",
        exe_starts: &["flycast"],
        esde_rules: &["FLYCAST"],
        flatpak_id: Some("org.flycast.Flycast"),
        xdg_root: Some("flycast"),
        portable: &[(Marker::Always, "")],
        installed: None,
        installed_macos: Some("~/Library/Application Support/Flycast"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: SP,
            rel: &["emu.cfg"],
        }],
    },
    EmulatorDef {
        id: "mame",
        name: "MAME",
        exe_starts: &["mame"],
        esde_rules: &["MAME"],
        flatpak_id: Some("org.mamedev.MAME"),
        xdg_root: Some("mame"),
        portable: &[(Marker::Always, "")],
        installed: None,
        // MAME's macOS inipath starts with $HOME/Library/Application Support/mame.
        installed_macos: Some("~/Library/Application Support/mame"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[],
    },
    EmulatorDef {
        id: "vita3k",
        name: "Vita3K",
        exe_starts: &["vita3k"],
        esde_rules: &["VITA3K"],
        flatpak_id: None,
        xdg_root: Some("Vita3K"),
        portable: &[(Marker::Always, "")],
        installed: None,
        // Vita3K's macOS pref path is ~/Library/Application Support/Vita3K/Vita3K.
        installed_macos: Some("~/Library/Application Support/Vita3K/Vita3K"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: Format::Yaml,
            rel: &["config.yml"],
        }],
    },
    EmulatorDef {
        id: "shadps4",
        name: "shadPS4",
        exe_starts: &["shadps4"],
        esde_rules: &["SHADPS4"],
        flatpak_id: Some("net.shadps4.shadPS4"),
        xdg_root: Some("shadPS4"),
        portable: &[(Marker::Always, "")],
        installed: None,
        // The macOS build's user folder is not documented yet; no adapter reads it.
        installed_macos: None,
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[],
    },
    EmulatorDef {
        id: "ares",
        name: "ares",
        exe_starts: &["ares"],
        esde_rules: &["ARES"],
        flatpak_id: Some("dev.ares.ares"),
        xdg_root: Some("ares"),
        portable: &[(Marker::File("settings.bml"), "")],
        installed: Some(r"%LOCALAPPDATA%\ares"),
        // settings.bml is BML: GameUnite gives ares its settings on the command line (--setting).
        installed_macos: Some("~/Library/Application Support/ares"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[],
    },
    EmulatorDef {
        id: "mgba",
        name: "mGBA",
        exe_starts: &["mgba"],
        esde_rules: &["MGBA"],
        flatpak_id: Some("io.mgba.mGBA"),
        xdg_root: Some("mgba"),
        portable: &[(Marker::File("portable.ini"), "")],
        installed: Some(r"%APPDATA%\mGBA"),
        // mGBA keeps XDG paths on macOS (mCoreConfigDirectory).
        installed_macos: Some("~/.config/mgba"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: QT,
            rel: &["config.ini"],
        }],
    },
    EmulatorDef {
        id: "stella",
        name: "Stella",
        exe_starts: &["stella"],
        esde_rules: &["STELLA"],
        flatpak_id: Some("io.github.stella_emu.Stella"),
        xdg_root: Some("stella"),
        portable: &[],
        installed: Some(r"%APPDATA%\Stella"),
        // The settings are a SQLite file: GameUnite uses Stella's command-line options.
        installed_macos: Some("~/Library/Application Support/Stella"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[],
    },
    EmulatorDef {
        id: "sameboy",
        name: "SameBoy",
        exe_starts: &["sameboy"],
        esde_rules: &["SAMEBOY"],
        flatpak_id: Some("io.github.sameboy.SameBoy"),
        xdg_root: Some("SameBoy"),
        portable: &[(Marker::File("prefs.bin"), "")],
        installed: Some(r"%APPDATA%\SameBoy"),
        // prefs.bin is a memory image, and the Mac app uses its own preferences: nothing to write.
        installed_macos: Some("~/Library/Application Support/SameBoy"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[],
    },
    EmulatorDef {
        id: "openmsx",
        name: "openMSX",
        exe_starts: &["openmsx"],
        esde_rules: &["OPENMSX"],
        flatpak_id: Some("org.openmsx.openMSX"),
        xdg_root: Some("~/.openMSX"),
        portable: &[],
        installed: Some(r"%DOCUMENTS%\openMSX"),
        // share/settings.xml is rewritten by openMSX: GameUnite uses its command-line options.
        installed_macos: Some("~/.openMSX"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "windows",
            format: QT,
            rel: &["share/imgui.ini"],
        }],
    },
    EmulatorDef {
        id: "scummvm",
        name: "ScummVM",
        exe_starts: &["scummvm"],
        esde_rules: &["SCUMMVM"],
        flatpak_id: Some("org.scummvm.ScummVM"),
        xdg_root: Some("scummvm"),
        portable: &[(Marker::File("scummvm.ini"), "")],
        installed: Some(r"%APPDATA%\ScummVM"),
        // One file of the Preferences folder, with a space in its name (macosx.cpp).
        installed_macos: Some("~/Library/Preferences"),
        macos_plist: false,
        android_config: AndroidConfig::Manual,
        files: &[FileDef {
            role: "main",
            format: QT,
            rel: &["scummvm.ini", "mac:ScummVM Preferences"],
        }],
    },
];

/// The emulator of an executable, from the longest matching start of its name.
pub fn identify(exe: &Path) -> Option<&'static EmulatorDef> {
    let file = exe.file_name()?.to_string_lossy().to_lowercase();
    if let Some(def) = KNOWN.iter().find(|e| {
        e.flatpak_id
            .is_some_and(|id| id.eq_ignore_ascii_case(&file))
    }) {
        return Some(def);
    }
    let stem = exe.file_stem()?.to_string_lossy().to_lowercase();
    let by_start = |text: &str| {
        KNOWN
            .iter()
            .flat_map(|e| e.exe_starts.iter().map(move |s| (e, *s)))
            .filter(|(_, s)| text.starts_with(s))
            .max_by_key(|(_, s)| s.len())
            .map(|(e, _)| e)
    };
    if let Some(def) = by_start(&stem) {
        return Some(def);
    }
    // Flatpak exports are named by their app id: `org.DolphinEmu.dolphin-emu`.
    let file = exe.file_name()?.to_string_lossy();
    let last = file.rsplit('.').next()?.to_lowercase();
    (last != stem).then(|| by_start(&last)).flatten()
}

/// The program is an emulator, by its whole name: `eden.exe`, `eden-cli.exe` and
/// `PPSSPPWindows64.exe` are, `EDENS ZERO.exe` is a game.
pub fn is_program(exe: &Path) -> bool {
    let Some(stem) = exe.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else {
        return false;
    };
    // Menu entries and Flatpaks name them by an id: `org.DolphinEmu.dolphin-emu`.
    let last = exe
        .file_name()
        .and_then(|n| n.to_str()?.rsplit('.').next().map(str::to_lowercase));
    let names = [Some(stem), last];
    let named = |start: &str| {
        // Short or common words only count alone.
        let alone = start.len() < 6 || start == "dolphin";
        names.iter().flatten().any(|n| {
            n.strip_prefix(start)
                .is_some_and(|rest| !alone || !rest.starts_with(char::is_alphabetic))
        })
    };
    identify(exe).is_some_and(|e| {
        e.exe_starts.iter().any(|s| named(s))
            || e.flatpak_id
                .is_some_and(|id| exe.as_os_str().eq_ignore_ascii_case(id))
    })
}

/// Programs shipped next to an emulator that do not play games: its command line, network
/// room, disc converter, updater… (`eden-cli.exe`, `azahar-room.exe`, `DolphinTool.exe`).
pub fn is_tool(exe: &Path) -> bool {
    const TOOLS: [&str; 17] = [
        "cli",
        "cmd",
        "room",
        "tool",
        "tools",
        "updater",
        "update",
        "uninstall",
        "uninstaller",
        "installer",
        "setup",
        "nogui",
        "headless",
        "server",
        "regtest",
        "salamander",
        "crashhandler",
    ];
    let Some(stem) = exe.file_stem() else {
        return false;
    };
    let stem = stem.to_string_lossy().to_lowercase();
    let start = KNOWN
        .iter()
        .flat_map(|e| e.exe_starts)
        .filter(|s| stem.starts_with(**s))
        .map(|s| s.len())
        .max()
        .unwrap_or(0);
    stem[start..]
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| TOOLS.contains(&w))
}

/// What some emulators ask on top of the first game, answered beforehand. Written only where the
/// emulator has nothing yet: a choice of the player stays.
pub struct FirstStart {
    pub role: &'static str,
    /// The file when the emulator has none.
    pub empty: &'static str,
    /// Section, then name.
    pub key: &'static [&'static str],
    pub value: &'static str,
}

pub fn first_start(id: &str) -> Option<FirstStart> {
    Some(match id {
        // Its assistant opens as long as this file is missing; the Mac version also says that it is
        // a preview.
        "cemu" => FirstStart {
            role: "main",
            empty: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<content></content>\n",
            key: &["content", "macos_disclaimer"],
            value: "true",
        },
        // "Would you like to enable the check for updates?": GameUnite does it.
        "scummvm" => FirstStart {
            role: "main",
            empty: "",
            key: &["scummvm", "updates_check"],
            value: "0",
        },
        // A window of settings over the game.
        "openmsx" => FirstStart {
            role: "windows",
            empty: "[openmsx][machine]\nshowQuickSetupEditor=0\n",
            key: &["openmsx][machine", "showQuickSetupEditor"],
            value: "0",
        },
        _ => return None,
    })
}

pub fn by_id(id: &str) -> Option<&'static EmulatorDef> {
    KNOWN.iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_game_named_like_an_emulator_is_not_one() {
        for exe in [
            "C:/e/Dolphin.exe",
            "/Applications/PPSSPPSDL.app",
            "pcsx2-qt.exe",
            "eden.exe",
            "eden-cli.exe",
            "org.DolphinEmu.dolphin-emu",
            "retroarch",
            "shadPS4QtLauncher.exe",
        ] {
            assert!(is_program(Path::new(exe)), "{exe}");
        }
        for exe in [
            "EDENS ZERO.exe",
            "DolphinTrainer.exe",
            "Hades.exe",
            "mameshiba.exe",
        ] {
            assert!(!is_program(Path::new(exe)), "{exe}");
        }
    }

    #[test]
    fn ids_are_unique_and_lower_case() {
        let mut seen = HashSet::new();
        for e in KNOWN {
            assert!(seen.insert(e.id), "{} twice", e.id);
            assert_eq!(e.id, e.id.to_lowercase());
            assert!(e.exe_starts.iter().all(|s| *s == s.to_lowercase()));
        }
    }

    #[test]
    fn identifies_by_the_start_of_the_executable_name() {
        assert_eq!(identify(Path::new(r"pcsx2-qt.exe")).unwrap().id, "pcsx2");
        assert_eq!(identify(Path::new(r"Dolphin.exe")).unwrap().id, "dolphin");
        assert_eq!(
            identify(Path::new(r"retroarch.exe")).unwrap().id,
            "retroarch"
        );
        assert_eq!(
            identify(Path::new(r"PPSSPPWindows64.exe")).unwrap().id,
            "ppsspp"
        );
        assert_eq!(
            identify(Path::new(r"xenia_canary.exe")).unwrap().id,
            "xenia"
        );
        assert!(identify(Path::new(r"notepad.exe")).is_none());
        // Executables of the macOS bundles (checked on a Mac).
        for (exe, id) in [
            (
                "/Applications/RetroArch.app/Contents/MacOS/RetroArch",
                "retroarch",
            ),
            ("/Applications/PCSX2.app/Contents/MacOS/PCSX2", "pcsx2"),
            (
                "/Applications/Dolphin.app/Contents/MacOS/Dolphin",
                "dolphin",
            ),
            (
                "/Applications/PPSSPPSDL.app/Contents/MacOS/PPSSPPSDL",
                "ppsspp",
            ),
            (
                "/Applications/melonDS.app/Contents/MacOS/melonDS",
                "melonds",
            ),
            ("/Applications/Azahar.app/Contents/MacOS/azahar", "azahar"),
            ("/Applications/Cemu.app/Contents/MacOS/Cemu", "cemu"),
            ("/Applications/Eden.app/Contents/MacOS/eden", "eden"),
        ] {
            assert_eq!(identify(Path::new(exe)).map(|d| d.id), Some(id), "{exe}");
        }
        assert_eq!(
            identify(Path::new(
                "/home/u/.local/share/flatpak/exports/bin/net.pcsx2.PCSX2"
            ))
            .unwrap()
            .id,
            "pcsx2"
        );
        assert_eq!(
            identify(Path::new(
                "/var/lib/flatpak/exports/bin/org.DolphinEmu.dolphin-emu"
            ))
            .unwrap()
            .id,
            "dolphin"
        );
    }

    #[test]
    fn flatpak_exports_are_identified_by_their_id() {
        assert_eq!(
            identify(Path::new(
                "/home/u/.local/share/flatpak/exports/bin/net.pcsx2.PCSX2"
            ))
            .unwrap()
            .id,
            "pcsx2"
        );
        assert_eq!(
            identify(Path::new(
                "/var/lib/flatpak/exports/bin/org.libretro.RetroArch"
            ))
            .unwrap()
            .id,
            "retroarch"
        );
    }

    #[test]
    fn longest_start_wins() {
        // "duckstation-qt" must not be taken for something shorter, and "rpcs3" not for "rpc".
        assert_eq!(
            identify(Path::new(r"duckstation-qt-x64-ReleaseLTCG.exe"))
                .unwrap()
                .id,
            "duckstation"
        );
    }

    #[test]
    fn roles_are_unique_per_emulator() {
        for e in KNOWN {
            let mut seen = HashSet::new();
            for f in e.files {
                assert!(seen.insert(f.role), "{}: role {} twice", e.id, f.role);
                assert!(!f.rel.is_empty());
            }
        }
    }

    #[test]
    fn lookup_by_id() {
        assert_eq!(by_id("cemu").unwrap().name, "Cemu");
        assert!(by_id("nope").is_none());
    }

    #[test]
    fn macos_roots_are_home_relative_and_never_windows_tokens() {
        for e in KNOWN {
            let Some(root) = e.installed_macos else {
                continue;
            };
            assert!(
                root.starts_with("~/"),
                "{}: macOS root must start with ~/: {root}",
                e.id
            );
            assert!(
                !root.contains('%'),
                "{}: Windows token in macOS root: {root}",
                e.id
            );
            assert!(
                !e.configure_only_on_macos(),
                "{}: no known emulator stores its settings in a binary plist yet",
                e.id
            );
        }
    }

    #[test]
    fn android_configuration_is_writable_only_where_a_shared_path_is_known() {
        assert_eq!(
            by_id("retroarch").unwrap().android_config,
            AndroidConfig::Writable {
                path: "retroarch.cfg"
            }
        );
        for id in [
            "dolphin",
            "duckstation",
            "flycast",
            "azahar",
            "vita3k",
            "ppsspp",
        ] {
            let def = by_id(id).unwrap();
            assert_eq!(def.android_config, AndroidConfig::Manual, "{id}");
            assert!(!def.android_config.is_writable(), "{id}");
        }
        for e in KNOWN {
            if let AndroidConfig::Writable { path } = e.android_config {
                assert!(!path.is_empty(), "{}: empty Android config path", e.id);
                assert!(
                    !path.contains(['\\', '/']),
                    "{}: the Android path is relative to the granted folder: {path}",
                    e.id
                );
            }
        }
    }

    #[test]
    fn e3_roles_are_declared() {
        let f = by_id("retroarch").unwrap().file("core-options").unwrap();
        assert_eq!(f.format, Format::RetroArchCfg);
        assert_eq!(f.rel, ["retroarch-core-options.cfg"].as_slice());

        let f = by_id("dolphin").unwrap().file("game").unwrap();
        assert_eq!(f.format, Format::Ini(Sep::Spaced));
        assert_eq!(f.rel, [r"GameSettings\{GAME}.ini"].as_slice());

        let r = by_id("rpcs3").unwrap();
        let f = r.file("patches").unwrap();
        assert_eq!(f.format, Format::YamlCreate);
        assert_eq!(
            f.rel,
            [r"config\patch_config.yml", "patch_config.yml"].as_slice()
        );
        let f = r.file("patches-root").unwrap();
        assert_eq!(f.format, Format::YamlCreate);
        assert_eq!(f.rel, ["patch_config.yml"].as_slice());
    }
}
