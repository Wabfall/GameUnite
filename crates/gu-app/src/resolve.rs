//! From a library game to what starts it (spec §6.1): command with the chosen emulator,
//! disc of a playlist, or store URI.

use crate::pipeline::{system_dir, Sources, PC_SYSTEM};
use anyhow::{anyhow, bail, Context};
use gu_core::{GameId, Loc};
use gu_esde::m3u::{is_m3u, m3u_discs};
use gu_esde::systems::{CommandDef, SystemDef};
use gu_launcher::{
    choose_command, resolve, HostEnv, IntentCtx, IntentError, IntentSpec, LaunchContext, Resolved,
};
use gu_library::{LaunchPrefs, Library};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorOption {
    pub label: String,
    pub available: bool,
    /// Program found, or why not.
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorChoice {
    pub options: Vec<EmulatorOption>,
    /// Label used now.
    pub current: Option<String>,
    /// GameUnite's own choice at this level (game or system).
    pub chosen: Option<String>,
    /// Label used once this level is back to "default".
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Plan {
    Command(Resolved),
    /// Android: the emulator is started with this intent, not a command line.
    Intent(IntentSpec),
    Store {
        uri: String,
        install_dir: Option<PathBuf>,
    },
    /// Played on a paired host through Moonlight.
    Remote {
        /// Host id (its certificate fingerprint).
        host: String,
        /// The host's game id.
        game: String,
    },
}

/// Which copy starts: the one on this machine, or the host's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlayLocation {
    #[default]
    Local,
    Remote,
}

impl PlayLocation {
    /// As the library keeps it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Remote => "remote",
        }
    }
}

/// Where Play starts a game when the screen does not say: the player's choice for this game, else
/// the setting, as far as the game is there. `remote`: `None` for a game only on this device,
/// `Some(false)` for one that is only on a host. `runner`: this device can run the host's game too.
pub fn play_from(
    chosen: Option<&str>,
    prefer: PlayLocation,
    remote: Option<bool>,
    runner: bool,
) -> PlayLocation {
    let here = remote != Some(false) || runner;
    let there = remote.is_some();
    let want = match chosen {
        Some("local") => PlayLocation::Local,
        Some("remote") => PlayLocation::Remote,
        _ => prefer,
    };
    match want {
        PlayLocation::Remote if there => PlayLocation::Remote,
        PlayLocation::Local if !here => PlayLocation::Remote,
        _ => PlayLocation::Local,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: GameId,
    pub name: String,
    pub system_id: String,
    pub system_full: String,
    /// Absolute game path (or the store key), first argument of the event scripts.
    pub script_path: String,
    /// Absolute file actually started (disc, ROM); empty for a folder or a store game.
    pub game_path: String,
    pub plan: Plan,
}

fn system_def<'a>(src: &'a Sources, system: &str) -> anyhow::Result<&'a SystemDef> {
    src.systems
        .iter()
        .find(|s| s.name == system)
        .ok_or_else(|| anyhow!("unknown system {system}"))
}

fn prefs_of(lib: &Library, id: GameId) -> anyhow::Result<LaunchPrefs> {
    lib.launch_prefs(id)?
        .ok_or_else(|| anyhow!("game {id} is not in the library"))
}

/// The system folder and the root of a game, from the library roots.
fn launch_dirs(src: &Sources, p: &LaunchPrefs, def: &SystemDef) -> (Loc, Loc) {
    let folder = p.kept_in.as_deref().unwrap_or(&p.system_id);
    let of_system = || src.dirs.iter().filter(|d| d.system == folder);
    let mut dirs: Vec<_> = of_system().filter(|d| d.root_id == p.root_id).collect();
    if dirs.is_empty() {
        dirs = of_system().collect();
    }
    // A console may have several folders (`snes` and `Super Nintendo`, or a mixed one): the
    // game is in the first that has its file, as the import read it.
    let found = match dirs.as_slice() {
        [one] => Some(*one),
        several => several
            .iter()
            .copied()
            .find(|d| match &d.only {
                Some(files) => files.contains(&p.path),
                None => src.storage.exists(&d.dir.join(&p.path)),
            })
            .or_else(|| several.first().copied()),
    };
    if let Some(d) = found {
        return (d.dir.clone(), d.root.clone());
    }
    let def = src.systems.iter().find(|s| s.name == folder).unwrap_or(def);
    (
        Loc::Path(system_dir(def, &src.rom_root)),
        Loc::Path(src.rom_root.clone()),
    )
}

/// Path given to the command, and folder of the gamelist entry when it is a folder.
fn launch_path(p: &LaunchPrefs, dir: &Loc) -> (String, Option<Loc>) {
    if let Some(link) = &p.folderlink {
        return (format!("{}/{link}", p.path), Some(dir.join(&p.path)));
    }
    // A disc of the playlist, or of a game on several discs without one (`disc_sets`).
    let several = is_m3u(&p.path)
        || (!p.is_dir && gu_core::title::disc(gu_core::title::stem(&p.path)).is_some());
    if let Some(disc) = p.disc_choice.as_deref().filter(|_| several) {
        let disc_loc = dir.join(disc);
        // A SAF tree cannot tell a file from a folder here: the playlist decides.
        if disc_loc.as_path().is_none_or(Path::is_file) {
            return (disc.to_string(), None);
        }
    }
    (p.path.clone(), p.is_dir.then(|| dir.join(&p.path)))
}

/// The pure part of an Android launch: a catalog command and an `androidpackage` component
/// become an intent (spec §7.2).
pub fn plan_intent(
    template: &str,
    component: &str,
    rom_path: Option<&str>,
    rom_saf: &str,
    rom_content: Option<&str>,
) -> Result<IntentSpec, IntentError> {
    gu_launcher::parse_intent(
        template,
        &IntentCtx {
            component,
            rom_path,
            rom_saf,
            rom_content,
        },
    )
}

/// GameNative's intent for a PC game with an eligible store key, when GameNative was found.
/// Pure so every platform tests it; only Android wires it into `prepare_at`.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn gamenative_plan(
    system_id: &str,
    store_key: Option<&str>,
    component: Option<&str>,
) -> Option<IntentSpec> {
    if system_id != PC_SYSTEM {
        return None;
    }
    crate::gamenative::intent(component?, store_key?)
}

/// What starts game `id` on this machine. `emulator`: a label for this launch only.
pub fn prepare(
    src: &Sources,
    lib: &Library,
    id: GameId,
    emulator: Option<&str>,
    env: &dyn HostEnv,
) -> anyhow::Result<Target> {
    prepare_at(src, lib, id, emulator, PlayLocation::Local, env)
}

/// What starts game `id`, here or on the host that shares it.
pub fn prepare_at(
    src: &Sources,
    lib: &Library,
    id: GameId,
    emulator: Option<&str>,
    location: PlayLocation,
    env: &dyn HostEnv,
) -> anyhow::Result<Target> {
    let p = prefs_of(lib, id)?;
    if location == PlayLocation::Remote {
        return on_its_host(lib, id, &p);
    }
    if rom_issue(src, lib, id)? == Some(crate::rom_check::RomIssue::Empty) {
        return Err(crate::rom_check::EmptyFile.into());
    }
    #[cfg(target_os = "android")]
    if let Some(target) = in_gamenative(src, id, &p, env) {
        return Ok(target);
    }
    // An installed Android app listed by the import (`android:<package>/<activity>`). Checked on
    // every platform: on desktop `intent_host` is absent, so playing it fails with a clear message.
    if p.system_id == crate::android_apps::SYSTEM {
        let app = p.launch_uri.as_deref();
        if let Some(spec) = app.and_then(crate::android_apps::app_plan) {
            let plan = Plan::Intent(spec);
            return Ok(Target::without_file(id, &p, "Android Games", &p.path, plan));
        }
    }
    if p.system_id == PC_SYSTEM {
        return by_its_store(id, &p);
    }
    let game = RomGame::find(src, &p, emulator, env)?;
    Ok(Target {
        id,
        name: p.name.clone(),
        system_id: p.system_id.clone(),
        system_full: game.def.full_name.clone(),
        script_path: src.storage.display_path(&game.dir.join(&p.path)),
        game_path: if game.entry_dir.is_none() {
            src.storage.display_path(&game.file())
        } else {
            String::new()
        },
        plan: game.plan(src, env).with_context(|| {
            format!(
                "{}/{} with \"{}\"",
                p.system_id,
                p.path,
                game.command.label.as_deref().unwrap_or("default")
            )
        })?,
    })
}

impl Target {
    /// A game that is no file here: `key` is what its store, its app or nothing calls it.
    fn without_file(id: GameId, p: &LaunchPrefs, system: &str, key: &str, plan: Plan) -> Self {
        Self {
            id,
            name: p.name.clone(),
            system_id: p.system_id.clone(),
            system_full: system.to_string(),
            script_path: key.to_string(),
            game_path: String::new(),
            plan,
        }
    }
}

/// The game played on the paired host that shares it.
fn on_its_host(lib: &Library, id: GameId, p: &LaunchPrefs) -> anyhow::Result<Target> {
    let detail = lib
        .game(id)?
        .ok_or_else(|| anyhow!("game {id} is not in the library"))?;
    let remote = detail
        .remote
        .ok_or_else(|| anyhow!("{} is not shared by a paired host", p.name))?;
    let plan = Plan::Remote {
        host: remote.host,
        game: remote.game,
    };
    let system = &detail.summary.system_name;
    Ok(Target::without_file(id, p, system, "", plan))
}

/// Android: a Steam or GOG game starts in GameNative, when it is installed.
#[cfg(target_os = "android")]
fn in_gamenative(src: &Sources, id: GameId, p: &LaunchPrefs, env: &dyn HostEnv) -> Option<Target> {
    let key = p.store_key.as_deref()?;
    let rule = crate::gamenative::RULE;
    let found = gu_launcher::find::find_emulator(&src.rules, rule, src.espath(), env).ok()?;
    let component = found.path.to_string_lossy();
    let spec = gamenative_plan(&p.system_id, Some(key), Some(&component))?;
    Some(Target::without_file(id, p, "PC", key, Plan::Intent(spec)))
}

/// A PC game: its store starts it.
fn by_its_store(id: GameId, p: &LaunchPrefs) -> anyhow::Result<Target> {
    if !p.installed {
        bail!(
            "{} is not installed: install it from its store first",
            p.name
        );
    }
    let plan = Plan::Store {
        uri: p.launch_uri.clone().context("no launch URI")?,
        install_dir: p.install_dir.as_ref().map(PathBuf::from),
    };
    Ok(Target::without_file(id, p, "PC", &p.path, plan))
}

/// A game file, and the command that starts it.
struct RomGame<'a> {
    def: &'a SystemDef,
    command: &'a CommandDef,
    /// The folder of the console.
    dir: Loc,
    #[cfg_attr(target_os = "android", allow(dead_code))]
    rom_root: Loc,
    /// In `dir`: the disc or the ROM started.
    path: String,
    /// The game, when it is a folder.
    entry_dir: Option<Loc>,
}

impl<'a> RomGame<'a> {
    fn find(
        src: &'a Sources,
        p: &LaunchPrefs,
        emulator: Option<&str>,
        env: &dyn HostEnv,
    ) -> anyhow::Result<Self> {
        let def = system_def(src, &p.system_id)?;
        let mut prefs = vec![emulator];
        prefs.extend(p.emulator_prefs());
        let present = first_present(src, def, env);
        if let Some(label) = present.as_deref() {
            prefs.push(Some(label));
        }
        let command = choose_command(def, &prefs)?;
        let (dir, rom_root) = launch_dirs(src, p, def);
        let (path, entry_dir) = launch_path(p, &dir);
        Ok(Self {
            def,
            command,
            dir,
            rom_root,
            path,
            entry_dir,
        })
    }

    fn file(&self) -> Loc {
        self.dir.join(&self.path)
    }

    #[cfg(not(target_os = "android"))]
    fn plan(&self, src: &Sources, env: &dyn HostEnv) -> anyhow::Result<Plan> {
        let ctx = LaunchContext {
            rom_root: self.rom_root.as_path().unwrap_or(Path::new("")),
            system_dir: self.dir.as_path().unwrap_or(Path::new("")),
            game_path: &self.path,
            entry_dir: self.entry_dir.as_ref().and_then(|l| l.as_path()),
            espath: src.espath(),
            rules: &src.rules,
        };
        let mut r = resolve(&self.command.template, &ctx, env)?;
        r.label = self.command.label.clone();
        Ok(Plan::Command(r))
    }

    #[cfg(target_os = "android")]
    fn plan(&self, src: &Sources, env: &dyn HostEnv) -> anyhow::Result<Plan> {
        let template = &self.command.template;
        let emulator = emulator_names(template)
            .into_iter()
            .next()
            .context("the command names no emulator")?;
        let found = gu_launcher::find::find_emulator(&src.rules, emulator, src.espath(), env)?;
        let component = found.path.to_string_lossy();
        let file = self.file();
        // A1.3: the document URI for SAF-accepting emulators, the path when it is known.
        let mut rom_path = src
            .storage
            .file_path(&file)
            .map(|p| p.to_string_lossy().into_owned());
        if crate::retroarch_android::core_of(template).is_some() {
            let package = component.split('/').next().unwrap_or(&component);
            let access = env.app_access(package);
            crate::retroarch_android::check_core(
                template,
                self.command.label.as_deref(),
                access.as_ref(),
                &src.retroarch_cores,
            )?;
            // It may not open files by path: the folder GameUnite was given is handed over.
            if access.is_some_and(|a| !a.reads_files) || rom_path.is_none() {
                rom_path = file
                    .document()
                    .and_then(crate::retroarch_android::tree_path)
                    .or(rom_path);
            }
        }
        // `%INJECT%` / `%FILEINJECT%` (`.app`, `.steam`…): the game file is a few bytes of text.
        let content = template
            .contains("INJECT%")
            .then(|| first_bytes(src, &file));
        let spec = plan_intent(
            template,
            &component,
            rom_path.as_deref(),
            file.document().unwrap_or(""),
            content.as_deref(),
        )?;
        Ok(Plan::Intent(spec))
    }
}

/// The beginning of a file, as text.
#[cfg(target_os = "android")]
fn first_bytes(src: &Sources, file: &Loc) -> String {
    let head = match file.as_path().filter(|p| p.is_file()) {
        Some(path) => std::fs::read(path).ok().map(|mut b| {
            b.truncate(4096);
            b
        }),
        None => src.storage.read_head(file, 4096),
    };
    String::from_utf8_lossy(&head.unwrap_or_default()).into_owned()
}

/// `<system>/<path>` to its command (ROM games only; `gameunite-cli check-systems`).
pub fn resolve_game(
    src: &Sources,
    lib: &Library,
    system: &str,
    path: &str,
    env: &dyn HostEnv,
) -> anyhow::Result<Resolved> {
    let id = lib
        .game_id(system, path)?
        .ok_or_else(|| anyhow!("{system}/{path} is not in the library"))?;
    match prepare(src, lib, id, None, env)?.plan {
        Plan::Command(r) => Ok(r),
        Plan::Intent(_) => bail!("{system}/{path} starts through an Android intent"),
        Plan::Store { .. } => bail!("{system}/{path} is a store game"),
        Plan::Remote { .. } => bail!("{system}/{path} is a remote game"),
    }
}

/// `%EMULATOR_<NAME>%` placeholders of a command template.
fn emulator_names(template: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("%EMULATOR_") {
        let after = &rest[start + "%EMULATOR_".len()..];
        let Some(end) = after.find('%') else {
            break;
        };
        out.push(&after[..end]);
        rest = &after[end..];
    }
    out
}

/// Emulators are apps on Android: a command can start when each of its `%EMULATOR_…%` is an
/// installed package. Elsewhere the whole command line must resolve (program and core).
const ANDROID: bool = cfg!(target_os = "android");

/// What a command starts here (shown next to it, and how variants of one program are told
/// apart), or why it cannot start.
fn ready(
    template: &str,
    ctx: &LaunchContext,
    src: &Sources,
    env: &dyn HostEnv,
    android: bool,
) -> Result<String, String> {
    if !android {
        return resolve(template, ctx, env)
            .map(|r| r.program.display().to_string())
            .map_err(|e| e.to_string());
    }
    let mut parts = Vec::new();
    let core = crate::retroarch_android::core_of(template);
    for name in emulator_names(template) {
        let found = gu_launcher::find::find_emulator(&src.rules, name, src.espath(), env)
            .map_err(|e| e.to_string())?;
        let component = found.path.display().to_string();
        let package = component.split('/').next().unwrap_or(&component);
        // A core RetroArch says it does not have cannot start anything.
        if core.is_some_and(|c| {
            crate::retroarch_android::has_core(env.app_access(package).as_ref(), c) == Some(false)
        }) {
            return Err(format!("no such core in {package}"));
        }
        parts.push(component);
    }
    // Other RetroArch versions keep their cores in a private folder: they cannot be checked,
    // only named, and each core stays its own choice.
    if let Some(core) = template
        .split_whitespace()
        .find_map(|w| w.strip_prefix("%EXTRA_LIBRETRO%="))
    {
        parts.push(core.rsplit('/').next().unwrap_or(core).to_string());
    }
    Ok(parts.join(" · "))
}

fn probe_ctx<'a>(src: &'a Sources, dir: &'a Path) -> LaunchContext<'a> {
    LaunchContext {
        rom_root: &src.rom_root,
        system_dir: dir,
        game_path: "game",
        entry_dir: None,
        espath: src.espath(),
        rules: &src.rules,
    }
}

/// The first command of the system that can start here: its emulator and, for a RetroArch
/// command, its core are found (on macOS cores are downloaded one by one, so RetroArch alone
/// says little).
fn first_present(src: &Sources, def: &SystemDef, env: &dyn HostEnv) -> Option<String> {
    first_present_on(src, def, env, ANDROID)
}

fn first_present_on(
    src: &Sources,
    def: &SystemDef,
    env: &dyn HostEnv,
    android: bool,
) -> Option<String> {
    let dir = system_dir(def, &src.rom_root);
    let ctx = probe_ctx(src, &dir);
    // A shell command ("Native port", "Shortcut or script") runs a script, not a ROM: it is
    // never picked over the system's own default, only kept when it is that default.
    let shell_only = |template: &str| {
        let names = emulator_names(template);
        !names.is_empty() && names.iter().all(|n| n.eq_ignore_ascii_case("OS-SHELL"))
    };
    let present: Vec<&gu_esde::systems::CommandDef> = def
        .commands
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            !emulator_names(&c.template).is_empty()
                && (*i == 0 || !shell_only(&c.template))
                && ready(&c.template, &ctx, src, env, android).is_ok()
        })
        .map(|(_, c)| c)
        .collect();
    // On Android a RetroArch core cannot be checked, while a standalone app the player
    // installed for this system can: that app goes first.
    let retroarch = |c: &&gu_esde::systems::CommandDef| {
        emulator_names(&c.template)
            .iter()
            .any(|n| n.eq_ignore_ascii_case("RETROARCH"))
    };
    let pick = if android {
        present
            .iter()
            .find(|c| !retroarch(c))
            // Then a core the player has, over the first one of the list.
            .or_else(|| {
                present.iter().find(|c| {
                    crate::retroarch_android::check_core(
                        &c.template,
                        None,
                        None,
                        &src.retroarch_cores,
                    )
                    .is_ok()
                })
            })
            .or_else(|| present.first())
    } else {
        present.first()
    };
    pick.and_then(|c| c.label.clone())
}

fn options(src: &Sources, def: &SystemDef, env: &dyn HostEnv) -> Vec<EmulatorOption> {
    options_on(src, def, env, ANDROID)
}

fn options_on(
    src: &Sources,
    def: &SystemDef,
    env: &dyn HostEnv,
    android: bool,
) -> Vec<EmulatorOption> {
    let dir = system_dir(def, &src.rom_root);
    let ctx = probe_ctx(src, &dir);
    def.commands
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let label = c.label.clone().unwrap_or_else(|| format!("#{}", i + 1));
            match ready(&c.template, &ctx, src, env, android) {
                Ok(detail) => EmulatorOption {
                    label,
                    available: true,
                    detail,
                },
                Err(detail) => EmulatorOption {
                    label,
                    available: false,
                    detail,
                },
            }
        })
        .collect()
}

/// What runs a console's games on Android: the installed app, or the ones that could.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AndroidEmulators {
    /// Name of the first one installed.
    pub installed: Option<String>,
    /// RetroArch has a core for it that is worth using.
    pub retroarch: bool,
    /// RetroArch is installed, but without any of the console's cores, or without saying so:
    /// the label of the first one.
    pub core_missing: Option<String>,
    /// That core as its file is named, to install it.
    pub core: Option<String>,
    /// The other apps, by name.
    pub apps: Vec<String>,
}

/// RetroArch's cores of these consoles are missing, unfinished or too slow on a phone.
const APP_ONLY: [&str; 5] = ["gc", "wii", "wiiu", "n3ds", "ps2"];

pub fn android_emulators(src: &Sources, system: &str, env: &dyn HostEnv) -> AndroidEmulators {
    let mut out = AndroidEmulators::default();
    let Ok(def) = system_def(src, system) else {
        return out;
    };
    for c in &def.commands {
        let core = crate::retroarch_android::core_of(&c.template);
        let retroarch = core.is_some();
        if retroarch && APP_ONLY.contains(&system) {
            continue;
        }
        let names = emulator_names(&c.template);
        let here = !names.is_empty()
            && names.iter().all(|n| {
                gu_launcher::find::find_emulator(&src.rules, n, src.espath(), env).is_ok()
            });
        let label = c.label.as_deref().unwrap_or_default();
        let name = match label.strip_suffix(" (Standalone)") {
            _ if retroarch => "RetroArch",
            Some(app) => app,
            None => label,
        };
        // Without its core, nothing starts: the same rule as when a game does.
        let no_core = here && core_unsure(&c.template, src, env);
        if no_core {
            if out.core_missing.is_none() {
                out.core_missing = Some(label.to_string());
                out.core = core.map(str::to_string);
            }
        } else if here && (out.installed.is_none() || !retroarch) {
            // An app made for the console goes first, as when a game starts.
            let better = out.installed.as_deref().is_none_or(|i| i == "RetroArch");
            if better {
                out.installed = Some(name.to_string());
            }
        }
        if retroarch {
            out.retroarch = true;
        } else if !name.is_empty() && !out.apps.iter().any(|a| a == name) {
            out.apps.push(name.to_string());
        }
    }
    if out.installed.is_some() {
        out.core_missing = None;
        out.core = None;
    }
    out
}

/// What a player chooses from: one entry per installed emulator. ES-DE's variants of one
/// emulator ("RPCS3 Shortcut", "RPCS3 Directory"…) start the same program and are told
/// apart by the game's format, which GameUnite already does; the current one is kept.
/// Emulators that are not installed are left out when one is.
fn player_options(all: Vec<EmulatorOption>, current: Option<String>) -> Vec<EmulatorOption> {
    if !all.iter().any(|o| o.available) {
        return all;
    }
    let mut out: Vec<EmulatorOption> = Vec::new();
    // The current label first, so that it is the one kept for its program.
    let (cur, rest): (Vec<_>, Vec<_>) = all
        .into_iter()
        .filter(|o| o.available)
        .partition(|o| current.as_deref() == Some(o.label.as_str()));
    for o in cur.into_iter().chain(rest) {
        if !out.iter().any(|k| k.detail.eq_ignore_ascii_case(&o.detail)) {
            out.push(o);
        }
    }
    out
}

fn label_of(def: &SystemDef, prefs: &[Option<&str>]) -> Option<String> {
    choose_command(def, prefs)
        .ok()
        .and_then(|c| c.label.clone())
}

/// PC games: store games, and ES-DE's shortcut systems (Windows, Steam, Epic), whose only
/// "emulator" is "Shortcut or script", and native Android apps, which start themselves:
/// nothing to choose, nothing to show.
fn no_emulator(system: &str) -> bool {
    matches!(
        system,
        PC_SYSTEM | "windows" | "steam" | "epic" | "androidgames" | "androidapps"
    )
}

/// Emulators for one game; `None` for a store game.
pub fn emulator_choice(
    src: &Sources,
    lib: &Library,
    id: GameId,
    env: &dyn HostEnv,
) -> anyhow::Result<Option<EmulatorChoice>> {
    let p = prefs_of(lib, id)?;
    if no_emulator(&p.system_id) {
        return Ok(None);
    }
    let def = system_def(src, &p.system_id)?;
    // The same order as `prepare`: the player's choices, then the first emulator present.
    let present = first_present(src, def, env);
    let mut prefs = p.emulator_prefs().to_vec();
    prefs.push(present.as_deref());
    let current = label_of(def, &prefs);
    Ok(Some(EmulatorChoice {
        options: player_options(options(src, def, env), current.clone()),
        current,
        chosen: p.game_override.clone(),
        fallback: label_of(
            def,
            &[
                p.system_override.as_deref(),
                p.system_alt.as_deref(),
                present.as_deref(),
            ],
        ),
    }))
}

/// Emulators for a whole system; `None` for PC games.
pub fn system_emulator_choice(
    src: &Sources,
    lib: &Library,
    system: &str,
    env: &dyn HostEnv,
) -> anyhow::Result<Option<EmulatorChoice>> {
    if no_emulator(system) {
        return Ok(None);
    }
    let def = system_def(src, system)?;
    let (chosen, alt) = lib.system_emulator(system)?;
    let present = first_present(src, def, env);
    let current = label_of(
        def,
        &[chosen.as_deref(), alt.as_deref(), present.as_deref()],
    );
    Ok(Some(EmulatorChoice {
        options: player_options(options(src, def, env), current.clone()),
        current,
        chosen,
        fallback: label_of(def, &[present.as_deref()]),
    }))
}

/// What Android says of the app a command starts.
fn command_access(
    template: &str,
    src: &Sources,
    env: &dyn HostEnv,
) -> Option<gu_launcher::AppAccess> {
    emulator_names(template).into_iter().find_map(|name| {
        let found = gu_launcher::find::find_emulator(&src.rules, name, src.espath(), env).ok()?;
        let component = found.path.display().to_string();
        env.app_access(component.split('/').next()?)
    })
}

/// A RetroArch command whose core neither RetroArch nor the player said is there (Android).
fn core_unsure(template: &str, src: &Sources, env: &dyn HostEnv) -> bool {
    if crate::retroarch_android::core_of(template).is_none() {
        return false;
    }
    let access = command_access(template, src, env);
    crate::retroarch_android::check_core(template, None, access.as_ref(), &src.retroarch_cores)
        .is_err()
}

/// Other emulators of the game's system found on this PC (launch error screen).
pub fn alternatives(
    src: &Sources,
    lib: &Library,
    id: GameId,
    used: Option<&str>,
    env: &dyn HostEnv,
) -> Vec<String> {
    let Ok(Some(c)) = emulator_choice(src, lib, id, env) else {
        return Vec::new();
    };
    let def = prefs_of(lib, id)
        .ok()
        .and_then(|p| system_def(src, &p.system_id).ok());
    // A core RetroArch cannot say it has: trying it would only ask the same question again.
    let unsure = |label: &str| {
        def.into_iter()
            .flat_map(|d| &d.commands)
            .any(|c| c.label.as_deref() == Some(label) && core_unsure(&c.template, src, env))
    };
    c.options
        .into_iter()
        .filter(|o| o.available && Some(o.label.as_str()) != used && !unsure(&o.label))
        .map(|o| o.label)
        .collect()
}

/// Why the game's file cannot start, from its first bytes (an empty file, an encrypted 3DS
/// dump); `None` when it looks fine, cannot be read, or is a folder or a store game.
pub fn rom_issue(
    src: &Sources,
    lib: &Library,
    id: GameId,
) -> anyhow::Result<Option<crate::rom_check::RomIssue>> {
    let p = prefs_of(lib, id)?;
    if no_emulator(&p.system_id) {
        return Ok(None);
    }
    let def = system_def(src, &p.system_id)?;
    let (dir, _) = launch_dirs(src, &p, def);
    let (game_path, entry_dir) = launch_path(&p, &dir);
    if entry_dir.is_some() || is_m3u(&game_path) {
        return Ok(None);
    }
    let Some(head) = src
        .storage
        .read_head(&dir.join(&game_path), crate::rom_check::HEAD)
    else {
        return Ok(None);
    };
    Ok(crate::rom_check::issue(&head, &game_path))
}

/// Discs of a game without a playlist: the files next to it, or in the folders next to its own
/// when each disc has a folder. Listed again here, so a disc added since the import counts.
fn loose_discs(src: &Sources, def: &SystemDef, dir: &Loc, path: &str) -> Vec<String> {
    use gu_core::title::{disc, stem};
    if disc(stem(path)).is_none() {
        return Vec::new();
    }
    let mut folders: Vec<&str> = path.split('/').collect();
    folders.pop();
    let own_folder = folders.last().is_some_and(|f| disc(f).is_some());
    if own_folder {
        folders.pop();
    }
    let base = folders.join("/");
    let start = if base.is_empty() {
        dir.clone()
    } else {
        dir.join(&base)
    };
    let at = |prefix: &str, name: &str| match prefix {
        "" => name.to_string(),
        p => format!("{p}/{name}"),
    };
    let mut roms = Vec::new();
    let mut add = |folder: &Loc, prefix: &str| {
        for e in src.storage.list(folder) {
            let known = e.name.rfind('.').is_some_and(|i| {
                def.extensions
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(&e.name[i..]))
            });
            // `._Game (Disc 1).iso`: what macOS leaves on a card, not a second disc 1.
            if !e.is_dir && known && !e.name.starts_with('.') {
                roms.push(gu_esde::scan::RomFile {
                    rel_path: at(prefix, &e.name),
                    is_dir: false,
                    size: e.size,
                });
            }
        }
    };
    if own_folder {
        for e in src.storage.list(&start) {
            if e.is_dir && disc(&e.name).is_some() {
                add(&e.loc, &at(&base, &e.name));
            }
        }
    } else {
        add(&start, &base);
    }
    gu_esde::extras::disc_sets(&roms)
        .remove(path)
        .unwrap_or_default()
}

/// Discs of a game, relative to the system folder: those of its `.m3u`, else those lying next
/// to its first one; empty for a game on one disc.
pub fn discs(src: &Sources, lib: &Library, id: GameId) -> anyhow::Result<Vec<String>> {
    let p = prefs_of(lib, id)?;
    if no_emulator(&p.system_id) || p.is_dir {
        return Ok(Vec::new());
    }
    let def = system_def(src, &p.system_id)?;
    let dir = launch_dirs(src, &p, def).0;
    if !is_m3u(&p.path) {
        return Ok(loose_discs(src, def, &dir, &p.path));
    }
    let loc = dir.join(&p.path);
    let text = match loc.as_path() {
        Some(path) => std::fs::read(path),
        None => src
            .storage
            .read_head(&loc, 1024 * 1024)
            .ok_or_else(|| std::io::Error::other("cannot read the playlist")),
    }
    .map(|b| String::from_utf8_lossy(&b).into_owned())
    .unwrap_or_default();
    Ok(m3u_discs(&text, &p.path))
}

/// Program of the default command of every system, when it resolves (one line per system).
pub fn default_programs(src: &Sources, env: &dyn HostEnv) -> Vec<(String, PathBuf)> {
    src.systems
        .iter()
        .filter_map(|def| {
            let dir = system_dir(def, &src.rom_root);
            let ctx = LaunchContext {
                rom_root: &src.rom_root,
                system_dir: &dir,
                game_path: "",
                entry_dir: None,
                espath: src.espath(),
                rules: &src.rules,
            };
            let cmd = def.commands.first()?;
            resolve(&cmd.template, &ctx, env)
                .ok()
                .map(|r| (def.name.clone(), r.program))
        })
        .collect()
}

/// `<system>/<file>`, or `steam:<appid>`, `epic:<app>`, `gog:<id>`…
pub fn split_game(arg: &str) -> anyhow::Result<(&str, &str)> {
    if let Some((store, _)) = arg.split_once(':') {
        if ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"].contains(&store) {
            return Ok((PC_SYSTEM, arg));
        }
    }
    arg.split_once('/')
        .ok_or_else(|| anyhow!("expected <system>/<file>, got {arg}"))
}

/// The game of `<system>/<file>`, as the command line and the scraper name it.
pub fn game_ref(lib: &Library, arg: &str) -> anyhow::Result<GameId> {
    let (system, path) = split_game(arg)?;
    lib.game_id(system, path)?
        .ok_or_else(|| anyhow!("{arg} is not in the library"))
}

#[cfg(test)]
mod tests {

    #[test]
    fn variants_of_one_emulator_show_once() {
        let o = |l: &str, ok: bool, d: &str| EmulatorOption {
            label: l.into(),
            available: ok,
            detail: d.into(),
        };
        let all = vec![
            o("RPCS3 Shortcut (Standalone)", true, "C:/e/rpcs3.exe"),
            o("RPCS3 Directory (Standalone)", true, "C:/e/rpcs3.exe"),
            o("Other", false, "not found"),
        ];
        let got = player_options(all, Some("RPCS3 Directory (Standalone)".into()));
        let labels: Vec<_> = got.iter().map(|x| x.label.as_str()).collect();
        assert_eq!(labels, vec!["RPCS3 Directory (Standalone)"]);
    }
    use super::*;
    use gu_core::SystemInfo;
    use gu_esde::find_rules::{FindRules, Rule, RuleKind};
    use gu_esde::systems::CommandDef;
    use gu_library::{ImportBatch, ImportGame, ImportSystem, Library, RemoteGame};
    use std::collections::HashSet;

    #[test]
    fn gamenative_starts_eligible_pc_games_only() {
        let c = Some("app.gamenative/.MainActivity");
        let spec = gamenative_plan(PC_SYSTEM, Some("steam:620"), c).unwrap();
        assert_eq!(spec.package, "app.gamenative");
        assert_eq!(spec.extras["app_id"], gu_launcher::Extra::Int(620));
        assert!(gamenative_plan("ps3", Some("steam:620"), c).is_none());
        assert!(gamenative_plan(PC_SYSTEM, Some("epic:Sugar"), c).is_none());
        assert!(gamenative_plan(PC_SYSTEM, None, c).is_none());
        assert!(gamenative_plan(PC_SYSTEM, Some("steam:620"), None).is_none());
    }

    #[derive(Default)]
    struct FakeHost {
        files: HashSet<PathBuf>,
        installed: Vec<String>,
        /// RetroArch's cores, when it says which ones it has.
        cores: Option<Vec<String>>,
    }

    impl HostEnv for FakeHost {
        fn app_access(&self, package: &str) -> Option<gu_launcher::AppAccess> {
            (package == "com.retroarch" && self.cores.is_some()).then(|| gu_launcher::AppAccess {
                cores: self.cores.clone(),
                ..Default::default()
            })
        }

        fn registry_app_path(&self, _exe: &str) -> Option<PathBuf> {
            None
        }
        fn registry_value(&self, _entry: &str) -> Option<String> {
            None
        }
        fn which(&self, _exe: &str) -> Option<PathBuf> {
            None
        }
        fn home(&self) -> Option<PathBuf> {
            None
        }
        fn exists(&self, path: &Path) -> bool {
            self.files.contains(path)
        }
        fn glob(&self, _pattern: &str) -> Vec<PathBuf> {
            Vec::new()
        }
        fn installed_packages(&self) -> Vec<String> {
            self.installed.clone()
        }
    }

    /// A GameCube-like system as ES-DE ships it for Android: a RetroArch core first, then
    /// standalone apps, plus the command of native Android games.
    fn android_gc(root: &Path, installed: &[&str]) -> (Sources, FakeHost) {
        let mut src = source(root);
        let cmd = |label: &str, template: &str| CommandDef {
            label: Some(label.into()),
            template: template.into(),
        };
        src.systems[0].commands = vec![
            cmd(
                "Dolphin",
                "%EMULATOR_RETROARCH% %EXTRA_LIBRETRO%=%INTERNALDATA%/%ANDROIDPACKAGE%/cores/dolphin_libretro_android.so %EXTRA_ROM%=%ROM%",
            ),
            cmd(
                "Dolphin (Standalone)",
                "%EMULATOR_DOLPHIN% %ACTION%=android.intent.action.VIEW %DATA%=%ROMSAF%",
            ),
            cmd("Dolphin MMJR (Standalone)", "%EMULATOR_DOLPHIN-MMJR% %DATA%=%ROMSAF%"),
        ];
        src.rules = gu_esde::find_rules::parse_find_rules(
            r#"<ruleList>
                <emulator name="RETROARCH"><rule type="androidpackage">
                    <entry>com.retroarch/com.retroarch.browser.retroactivity.RetroActivityFuture</entry>
                </rule></emulator>
                <emulator name="DOLPHIN"><rule type="androidpackage">
                    <entry>org.dolphinemu.dolphinemu/.ui.main.MainActivity</entry>
                </rule></emulator>
                <emulator name="DOLPHIN-MMJR"><rule type="androidpackage">
                    <entry>org.mm.jr/org.dolphinemu.dolphinemu.ui.main.MainActivity</entry>
                </rule></emulator>
            </ruleList>"#,
        )
        .unwrap();
        let env = FakeHost {
            installed: installed.iter().map(|p| p.to_string()).collect(),
            ..Default::default()
        };
        (src, env)
    }

    #[test]
    fn mac_side_files_are_not_discs() {
        let tmp = tempfile::tempdir().unwrap();
        let src = source(tmp.path());
        let dir = tmp.path().join("roms/snes");
        std::fs::create_dir_all(&dir).unwrap();
        let (one, two) = (
            "Resident Evil 4 (Disc 1).zip",
            "Resident Evil 4 (Disc 2).zip",
        );
        for f in [one, two] {
            std::fs::write(dir.join(f), "x").unwrap();
            std::fs::write(dir.join(format!("._{f}")), "x").unwrap();
        }
        let got = loose_discs(&src, &src.systems[0], &Loc::Path(dir), one);
        assert_eq!(got, [one, two]);
    }

    #[test]
    fn an_empty_game_file_is_reported_before_launching() {
        let tmp = tempfile::tempdir().unwrap();
        let src = source(tmp.path());
        let (lib, id) = library();
        std::fs::create_dir_all(tmp.path().join("roms/snes")).unwrap();
        std::fs::write(tmp.path().join("roms/snes/A.zip"), b"").unwrap();
        assert_eq!(
            rom_issue(&src, &lib, id).unwrap(),
            Some(crate::rom_check::RomIssue::Empty)
        );
        let error = prepare(&src, &lib, id, None, &FakeHost::default()).unwrap_err();
        assert!(error.is::<crate::rom_check::EmptyFile>(), "{error:#}");
        std::fs::write(tmp.path().join("roms/snes/A.zip"), b"PK\x03\x04").unwrap();
        assert_eq!(rom_issue(&src, &lib, id).unwrap(), None);
        // A file that cannot be read says nothing.
        std::fs::remove_file(tmp.path().join("roms/snes/A.zip")).unwrap();
        assert_eq!(rom_issue(&src, &lib, id).unwrap(), None);
    }

    #[test]
    fn android_options_are_the_installed_apps() {
        let tmp = tempfile::tempdir().unwrap();
        let (src, env) = android_gc(tmp.path(), &["com.retroarch", "org.dolphinemu.dolphinemu"]);
        let got: Vec<(String, bool)> = options_on(&src, &src.systems[0], &env, true)
            .into_iter()
            .map(|o| (o.label, o.available))
            .collect();
        assert_eq!(
            got,
            vec![
                ("Dolphin".into(), true),
                ("Dolphin (Standalone)".into(), true),
                ("Dolphin MMJR (Standalone)".into(), false),
            ]
        );
        // RetroArch cores stay apart: their core is part of what they start.
        let ra = &options_on(&src, &src.systems[0], &env, true)[0];
        assert!(
            ra.detail.contains("dolphin_libretro_android.so"),
            "{}",
            ra.detail
        );
    }

    #[test]
    fn a_console_tells_which_android_apps_run_it() {
        let tmp = tempfile::tempdir().unwrap();
        // The fixture's system is the SNES: RetroArch counts there.
        let (mut src, env) = android_gc(tmp.path(), &["com.retroarch"]);
        // It does not say which cores it has: the console is not promised to be ready.
        let got = android_emulators(&src, "snes", &env);
        assert_eq!(
            (got.installed.as_deref(), got.core.as_deref()),
            (None, Some("dolphin"))
        );
        src.retroarch_cores = vec!["dolphin".into()];
        let got = android_emulators(&src, "snes", &env);
        assert_eq!(got.installed.as_deref(), Some("RetroArch"));
        assert!(got.retroarch);
        assert_eq!(got.apps, vec!["Dolphin", "Dolphin MMJR"]);
        let (src, env) = android_gc(tmp.path(), &["com.retroarch", "org.dolphinemu.dolphinemu"]);
        assert_eq!(
            android_emulators(&src, "snes", &env).installed.as_deref(),
            Some("Dolphin")
        );
        assert_eq!(
            android_emulators(&src, "unknown", &env),
            AndroidEmulators::default()
        );
    }

    /// The Play Store's RetroArch lists its cores: without the console's, it is not ready.
    #[test]
    fn retroarch_without_the_console_s_core_does_not_run_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (src, mut env) = android_gc(tmp.path(), &["com.retroarch"]);
        env.cores = Some(vec!["mupen64plus_next_gles3".into()]);
        let got = android_emulators(&src, "snes", &env);
        assert_eq!(got.installed, None);
        assert_eq!(got.core_missing.as_deref(), Some("Dolphin"));
        assert_eq!(got.core.as_deref(), Some("dolphin"));
        env.cores = Some(vec!["dolphin".into()]);
        let got = android_emulators(&src, "snes", &env);
        assert_eq!(got.installed.as_deref(), Some("RetroArch"));
        assert_eq!(got.core_missing, None);
        // Another app runs the console: nothing is missing.
        let (src, mut env) =
            android_gc(tmp.path(), &["com.retroarch", "org.dolphinemu.dolphinemu"]);
        env.cores = Some(Vec::new());
        let got = android_emulators(&src, "snes", &env);
        assert_eq!(got.installed.as_deref(), Some("Dolphin"));
        assert_eq!(got.core_missing, None);
    }

    #[test]
    fn a_core_nobody_vouches_for_is_not_offered() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut src, env) =
            android_gc(tmp.path(), &["com.retroarch", "org.dolphinemu.dolphinemu"]);
        let cmds = src.systems[0].commands.clone();
        assert!(core_unsure(&cmds[0].template, &src, &env));
        assert!(
            !core_unsure(&cmds[1].template, &src, &env),
            "an app is seen"
        );
        src.retroarch_cores = vec!["dolphin".into()];
        assert!(!core_unsure(&cmds[0].template, &src, &env));
    }

    #[test]
    fn android_prefers_an_installed_standalone_app_over_a_retroarch_core() {
        let tmp = tempfile::tempdir().unwrap();
        let (src, env) = android_gc(tmp.path(), &["com.retroarch", "org.dolphinemu.dolphinemu"]);
        assert_eq!(
            first_present_on(&src, &src.systems[0], &env, true).as_deref(),
            Some("Dolphin (Standalone)")
        );
        let (src, env) = android_gc(tmp.path(), &["com.retroarch"]);
        assert_eq!(
            first_present_on(&src, &src.systems[0], &env, true).as_deref(),
            Some("Dolphin")
        );
        let (src, env) = android_gc(tmp.path(), &[]);
        assert_eq!(first_present_on(&src, &src.systems[0], &env, true), None);
    }

    #[test]
    fn android_app_commands_need_no_emulator() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut src, env) = android_gc(tmp.path(), &[]);
        src.systems[0].commands = vec![CommandDef {
            label: Some("Android Game".into()),
            template: "%ANDROIDAPP%=%FILEINJECT%".into(),
        }];
        let o = options_on(&src, &src.systems[0], &env, true);
        assert!(o[0].available);
        // Their game page offers no emulator to choose.
        assert!(no_emulator("androidgames") && no_emulator("androidapps"));
        assert!(!no_emulator("gba"));
    }

    fn source(root: &Path) -> Sources {
        Sources {
            location: None,
            esde_settings: gu_esde::settings::EsdeSettings::default(),
            rom_root: root.join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: vec![crate::roots::SystemDir {
                root_id: "main".into(),
                root: Loc::Path(root.join("roms")),
                system: "snes".into(),
                dir: Loc::Path(root.join("roms/snes")),
                only: None,
            }],
            unrecognised: Vec::new(),
            media_root: root.join("media"),
            systems: vec![SystemDef {
                name: "snes".into(),
                full_name: "Super Nintendo".into(),
                path: "%ROMPATH%/snes".into(),
                extensions: vec![".zip".into()],
                commands: vec![
                    CommandDef {
                        label: Some("A".into()),
                        template: "%EMULATOR_PCSX2% %ROM%".into(),
                    },
                    CommandDef {
                        label: Some("B".into()),
                        template: "%EMULATOR_RETROARCH% %ROM%".into(),
                    },
                ],
                platforms: vec!["snes".into()],
            }],
            catalog: Vec::new(),
            system_sources: Default::default(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn library() -> (Library, GameId) {
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "snes".into(),
                        name: "SNES".into(),
                        full_name: "Super Nintendo".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::from("roms/snes"),
                        extensions: vec![".zip".into()],
                        platform_ids: vec!["snes".into()],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![ImportGame::new("A.zip", "A", "esde")],
                }],
                collections: Vec::new(),
            },
            1,
        )
        .unwrap();
        let id = lib.game_id("snes", "A.zip").unwrap().unwrap();
        (lib, id)
    }

    #[test]
    fn a_game_starts_from_the_folder_that_holds_it() {
        let tmp = tempfile::tempdir().unwrap();
        let mut src = source(tmp.path());
        let (lib, id) = library();
        let dir = |system: &str, folder: &str, only: Option<&str>| crate::roots::SystemDir {
            root_id: "main".into(),
            root: Loc::Path(tmp.path().join("roms")),
            system: system.into(),
            dir: Loc::Path(tmp.path().join("roms").join(folder)),
            only: only.map(|f| vec![f.to_string()]),
        };
        src.dirs.push(dir("psx", "PlayStation", None));
        src.dirs.push(dir("snes", "Downloads", Some("Loose.zip")));
        let mut p = lib.launch_prefs(id).unwrap().unwrap();
        let at = |p: &LaunchPrefs| launch_dirs(&src, p, &src.systems[0]).0;
        let roms = |f: &str| Loc::Path(tmp.path().join("roms").join(f));
        assert_eq!(at(&p), roms("snes"));
        p.path = "Loose.zip".into();
        assert_eq!(at(&p), roms("Downloads"), "a mixed folder names its games");
        p.kept_in = Some("psx".into());
        assert_eq!(at(&p), roms("PlayStation"), "a corrected console");
    }

    fn rules_with_retroarch_only() -> FindRules {
        let mut rules = FindRules::default();
        rules.emulators.insert(
            "RETROARCH".into(),
            vec![Rule {
                kind: RuleKind::StaticPath,
                entries: vec![r"C:\RA\retroarch.exe".into()],
            }],
        );
        rules.emulators.insert(
            "PCSX2".into(),
            vec![Rule {
                kind: RuleKind::StaticPath,
                entries: vec![r"C:\P\pcsx2.exe".into()],
            }],
        );
        rules
    }

    fn env() -> FakeHost {
        FakeHost {
            files: [PathBuf::from(r"C:\RA\retroarch.exe")].into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_game_starts_from_the_folder_that_has_it() {
        let tmp = tempfile::tempdir().unwrap();
        let mut src = source(tmp.path());
        let folder = |name: &str, only: Option<Vec<String>>| crate::roots::SystemDir {
            root_id: "main".into(),
            root: Loc::Path(tmp.path().join("roms")),
            system: "snes".into(),
            dir: Loc::Path(tmp.path().join("roms").join(name)),
            only,
        };
        std::fs::create_dir_all(tmp.path().join("roms/snes")).unwrap();
        std::fs::create_dir_all(tmp.path().join("roms/Super Nintendo")).unwrap();
        std::fs::write(tmp.path().join("roms/Super Nintendo/A.zip"), b"PK").unwrap();
        let (lib, id) = library();
        let p = prefs_of(&lib, id).unwrap();
        let dir = |src: &Sources| match launch_dirs(src, &p, &src.systems[0]).0 {
            Loc::Path(p) => p,
            other => panic!("{other:?}"),
        };
        src.dirs = vec![folder("snes", None), folder("Super Nintendo", None)];
        assert_eq!(dir(&src), tmp.path().join("roms/Super Nintendo"));
        // A mixed folder: its list decides, even while the file cannot be seen.
        src.dirs = vec![
            folder("snes", None),
            folder("Downloads", Some(vec!["Other.zip".into()])),
            folder("Mixed", Some(vec!["A.zip".into()])),
        ];
        assert_eq!(dir(&src), tmp.path().join("roms/Mixed"));
        // Nowhere: the first folder, so the error names a real place.
        src.dirs = vec![folder("snes", None), folder("Other", None)];
        assert_eq!(dir(&src), tmp.path().join("roms/snes"));
    }

    #[test]
    fn the_default_command_is_the_first_emulator_present() {
        let tmp = tempfile::tempdir().unwrap();
        let mut src = source(tmp.path());
        src.rules = rules_with_retroarch_only();
        let (lib, id) = library();
        let t = prepare(&src, &lib, id, None, &env()).unwrap();
        match t.plan {
            Plan::Command(r) => {
                assert_eq!(r.label.as_deref(), Some("B"));
                assert_eq!(r.program, PathBuf::from(r"C:\RA\retroarch.exe"));
            }
            _ => panic!("expected a command"),
        }
    }

    #[test]
    fn a_retroarch_command_without_its_core_is_not_the_default() {
        let tmp = tempfile::tempdir().unwrap();
        let mut src = source(tmp.path());
        src.rules = rules_with_retroarch_only();
        src.rules.cores.insert(
            "RETROARCH".into(),
            vec![Rule {
                kind: RuleKind::CorePath,
                entries: vec![r"C:\RA\cores".into()],
            }],
        );
        src.systems[0].commands = vec![
            CommandDef {
                label: Some("DeSmuME".into()),
                template: "%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/desmume_libretro.dylib %ROM%"
                    .into(),
            },
            CommandDef {
                label: Some("melonDS DS".into()),
                template: "%EMULATOR_RETROARCH% -L %CORE_RETROARCH%/melondsds_libretro.dylib %ROM%"
                    .into(),
            },
        ];
        let mut host = env();
        host.files
            .insert(PathBuf::from(r"C:\RA\cores").join("melondsds_libretro.dylib"));
        let (lib, id) = library();
        let t = prepare(&src, &lib, id, None, &host).unwrap();
        let Plan::Command(r) = t.plan else {
            panic!("expected a command")
        };
        assert_eq!(r.label.as_deref(), Some("melonDS DS"));
    }

    #[test]
    fn a_shell_command_is_not_picked_for_a_rom() {
        let tmp = tempfile::tempdir().unwrap();
        let mut src = source(tmp.path());
        src.rules = rules_with_retroarch_only();
        src.rules.emulators.insert(
            "OS-SHELL".into(),
            vec![Rule {
                kind: RuleKind::StaticPath,
                entries: vec!["/bin/zsh".into()],
            }],
        );
        src.systems[0].commands = vec![
            CommandDef {
                label: Some("Mupen64Plus-Next".into()),
                template: "%EMULATOR_PCSX2% %ROM%".into(),
            },
            CommandDef {
                label: Some("Native port".into()),
                template: "%EMULATOR_OS-SHELL% %ROM%".into(),
            },
            CommandDef {
                label: Some("RetroArch".into()),
                template: "%EMULATOR_RETROARCH% %ROM%".into(),
            },
        ];
        let mut host = env();
        host.files.insert(PathBuf::from("/bin/zsh"));
        let (lib, id) = library();
        let t = prepare(&src, &lib, id, None, &host).unwrap();
        let Plan::Command(r) = t.plan else {
            panic!("expected a command")
        };
        assert_eq!(r.label.as_deref(), Some("RetroArch"));
    }

    #[test]
    fn a_user_choice_wins_even_when_its_emulator_is_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut src = source(tmp.path());
        src.rules = rules_with_retroarch_only();
        let (mut lib, id) = library();
        lib.set_game_emulator(id, Some("A")).unwrap();
        let e = prepare(&src, &lib, id, None, &env()).unwrap_err();
        assert!(format!("{e:#}").contains("with \"A\""), "{e:#}");
    }

    #[test]
    fn a_game_with_a_host_copy_starts_here_or_there() {
        let tmp = tempfile::tempdir().unwrap();
        let src = source(tmp.path());
        let mut lib = Library::open_in_memory().unwrap();
        let mut portal = ImportGame::new("steam:1", "Portal", "steam");
        portal.launch_uri = Some("steam://rungameid/1".into());
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "pcgames".into(),
                        name: "PC".into(),
                        full_name: "PC".into(),
                        manufacturer: None,
                        year: None,
                        rom_dir: PathBuf::new(),
                        extensions: vec![],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![portal],
                }],
                collections: Vec::new(),
            },
            1,
        )
        .unwrap();
        let id = lib.game_id("pcgames", "steam:1").unwrap().unwrap();
        lib.sync_remote(
            "host-a",
            &[RemoteGame {
                host_id: "host-a".into(),
                game_id: "77".into(),
                system: "pcgames".into(),
                system_name: "PC".into(),
                name: "Portal".into(),
                key: Some("steam:1".into()),
                installed: true,
                playtime_s: 0,
                last_played: None,
                players_max: None,
                genre: None,
                year: None,
                description: None,
                media: Vec::new(),
            }],
            2,
        )
        .unwrap();
        let local = prepare(&src, &lib, id, None, &env()).unwrap();
        assert!(matches!(local.plan, Plan::Store { .. }), "{local:?}");
        let remote = prepare_at(&src, &lib, id, None, PlayLocation::Remote, &env()).unwrap();
        assert_eq!(
            remote.plan,
            Plan::Remote {
                host: "host-a".into(),
                game: "77".into()
            }
        );
    }

    #[test]
    fn emulator_names_of_a_template() {
        assert_eq!(
            emulator_names("%EMULATOR_RETROARCH% -L %CORE_RETROARCH%\\x.dll %ROM%"),
            vec!["RETROARCH"]
        );
        assert!(emulator_names("%ROM%").is_empty());
    }

    fn android_template(system: &str, label: Option<&str>) -> String {
        let catalog = gu_systems::catalog();
        let def = catalog
            .systems
            .iter()
            .find(|s| s.id == system)
            .unwrap_or_else(|| panic!("{system} is not in the catalog"));
        def.commands_for(gu_core::Platform::Android)
            .iter()
            .find(|c| label.is_none_or(|label| c.label.as_deref() == Some(label)))
            .unwrap_or_else(|| panic!("{system} has no Android command {label:?}"))
            .template
            .clone()
    }

    #[test]
    fn the_catalog_retroarch_command_becomes_an_intent() {
        let spec = plan_intent(
            &android_template("snes", None),
            "com.retroarch.aarch64/com.retroarch.browser.retroactivity.RetroActivityFuture",
            Some("/storage/emulated/0/ROMs/snes/Mario.sfc"),
            "",
            None,
        )
        .unwrap();
        assert_eq!(spec.package, "com.retroarch.aarch64");
        assert_eq!(
            spec.activity.as_deref(),
            Some("com.retroarch.browser.retroactivity.RetroActivityFuture")
        );
        assert_eq!(
            spec.extras["CONFIGFILE"],
            gu_launcher::Extra::Str(
                "/storage/emulated/0/Android/data/com.retroarch.aarch64/files/retroarch.cfg".into()
            )
        );
        assert_eq!(
            spec.extras["ROM"],
            gu_launcher::Extra::Str("/storage/emulated/0/ROMs/snes/Mario.sfc".into())
        );
    }

    #[test]
    fn the_catalog_dolphin_command_receives_the_saf_uri() {
        let spec = plan_intent(
            &android_template("gc", Some("Dolphin (Standalone)")),
            "org.dolphinemu.dolphinemu/.ui.main.TvMainActivity",
            None,
            "content://dolphin/doc",
            None,
        )
        .unwrap();
        assert_eq!(spec.action.as_deref(), Some("android.intent.action.MAIN"));
        assert_eq!(
            spec.category.as_deref(),
            Some("android.intent.category.LEANBACK_LAUNCHER")
        );
        assert_eq!(
            spec.extras["AutoStartFile"],
            gu_launcher::Extra::Str("content://dolphin/doc".into())
        );
        assert!(spec.grant_read);
    }

    #[test]
    fn the_catalog_ppsspp_command_opens_the_document() {
        let spec = plan_intent(
            &android_template("psp", Some("PPSSPP (Standalone)")),
            "org.ppsspp.ppsspp/org.ppsspp.ppsspp.PpssppActivity",
            None,
            "content://ppsspp/doc",
            None,
        )
        .unwrap();
        assert_eq!(spec.action.as_deref(), Some("android.intent.action.VIEW"));
        assert_eq!(
            spec.category.as_deref(),
            Some("android.intent.category.DEFAULT")
        );
        assert_eq!(spec.data.as_deref(), Some("content://ppsspp/doc"));
        assert!(spec.grant_read);
    }

    #[test]
    fn a_path_only_catalog_command_without_a_path_says_so() {
        let err = plan_intent(
            &android_template("psx", Some("ePSXe (Standalone)")),
            "com.epsxe.ePSXe/.ePSXe",
            None,
            "content://psx/doc",
            None,
        )
        .unwrap_err();
        assert_eq!(err, IntentError::NeedsFilePath);
    }

    #[test]
    fn a_steam_shortcut_file_starts_its_game_in_gamenative() {
        let spec = plan_intent(
            &android_template("steam", None),
            "app.gamenative/app.gamenative.MainActivity",
            None,
            "",
            Some(
                " 620
",
            ),
        )
        .unwrap();
        assert_eq!(spec.package, "app.gamenative");
        assert_eq!(
            spec.extras["game_source"],
            gu_launcher::Extra::Str("STEAM".into())
        );
        assert_eq!(spec.extras["app_id"], gu_launcher::Extra::Int(620));
    }

    #[test]
    fn a_shortcut_file_command_without_content_says_so() {
        let err = plan_intent(
            &android_template("steam", None),
            "app.gamenative/app.gamenative.MainActivity",
            None,
            "",
            None,
        )
        .unwrap_err();
        assert_eq!(err, IntentError::NeedsFileContent);
    }

    #[test]
    fn play_starts_where_the_player_chose_as_far_as_the_game_is_there() {
        use PlayLocation::{Local, Remote};
        // Only on this device: here, whatever was chosen before the host left.
        assert_eq!(play_from(Some("remote"), Remote, None, false), Local);
        // Only on a host: there; here too once this device can run it.
        assert_eq!(play_from(None, Local, Some(false), false), Remote);
        assert_eq!(play_from(None, Local, Some(false), true), Local);
        assert_eq!(play_from(Some("remote"), Local, Some(false), true), Remote);
        // In both places: the choice, else the setting.
        assert_eq!(play_from(None, Remote, Some(true), false), Remote);
        assert_eq!(play_from(None, Local, Some(true), false), Local);
        assert_eq!(play_from(Some("local"), Remote, Some(true), false), Local);
    }
}
