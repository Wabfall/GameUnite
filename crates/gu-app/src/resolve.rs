//! Resolving a library game to a launch command.

use crate::pipeline::{system_dir, Sources};
use anyhow::{anyhow, Context};
use gu_launcher::{choose_command, resolve, HostEnv, LaunchContext, Resolved};
use gu_library::Library;

pub fn resolve_game(
    src: &Sources,
    lib: &Library,
    system: &str,
    path: &str,
    env: &dyn HostEnv,
) -> anyhow::Result<Resolved> {
    let def = src
        .systems
        .iter()
        .find(|s| s.name == system)
        .ok_or_else(|| anyhow!("unknown system {system}"))?;
    let (sys_alt, game_alt) = lib.alt_emulators(system, path)?;
    let cmd = choose_command(def, sys_alt.as_deref(), game_alt.as_deref())?;
    let dir = system_dir(def, &src.rom_root);
    // A folder game with a <folderlink> is launched through that file, as in ES-DE.
    let game_path = match lib
        .game_id(system, path)?
        .map(|id| lib.game(id))
        .transpose()?
        .flatten()
    {
        Some(d) if d.folderlink.is_some() => format!("{path}/{}", d.folderlink.unwrap_or_default()),
        _ => path.to_string(),
    };
    let ctx = LaunchContext {
        rom_root: &src.rom_root,
        system_dir: &dir,
        game_path: &game_path,
        espath: src.espath(),
        rules: &src.rules,
    };
    let mut r = resolve(&cmd.template, &ctx, env).with_context(|| {
        format!(
            "{system}/{path} with \"{}\"",
            cmd.label.as_deref().unwrap_or("default")
        )
    })?;
    r.label = cmd.label.clone();
    Ok(r)
}
