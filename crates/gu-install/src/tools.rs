//! What GameUnite installed, on this computer: the catalogue in use, the list of installs, and
//! the tools that are not emulators (Legendary, gogdl, Apollo, Moonlight).

use crate::installs::Installs;
use crate::Catalog;
use gu_core::AppPaths;
use std::path::PathBuf;

pub fn installs_path(paths: &AppPaths) -> std::path::PathBuf {
    paths.emulators_dir().join("installs.json")
}

/// Installs a catalogue tool (Legendary, gogdl) without turning it into an emulator.
pub fn install_tool(paths: &AppPaths, http: &dyn gu_http::Http, id: &str) -> anyhow::Result<()> {
    let cat = catalog();
    let e = cat
        .entry(id)
        .ok_or_else(|| anyhow::anyhow!("{id} is not in the catalogue"))?;
    let mut ins = installed(paths);
    crate::installs::install(
        http,
        e,
        &paths.emulators_dir(),
        &mut ins,
        gu_core::time::now(),
    )?;
    ins.save(&installs_path(paths))?;
    Ok(())
}

pub fn installed(paths: &AppPaths) -> Installs {
    Installs::load(&installs_path(paths))
}

pub fn catalog() -> Catalog {
    // Test hook: the end-to-end tests point the application at a local catalogue.
    #[cfg(debug_assertions)]
    if let Some(text) =
        std::env::var_os("GU_TEST_CATALOG").and_then(|path| std::fs::read_to_string(path).ok())
    {
        if let Ok(cat) = serde_json::from_str(&text) {
            return cat;
        }
        tracing::warn!("GU_TEST_CATALOG: could not read the catalogue");
    }
    let mut cat = crate::remote::current_or_embedded();
    let paths = AppPaths::detect();
    let live = crate::live::Live::load(&paths.cache_dir);
    crate::live::overlay(
        &mut cat,
        &live,
        crate::catalog::Target::current(),
        env!("CARGO_PKG_VERSION"),
    );
    cat
}

/// The tool installed by GameUnite, when it is.
pub fn tool_exe(paths: &AppPaths, id: &str) -> Option<PathBuf> {
    let ins = installed(paths);
    let i = ins.emulators.get(id)?;
    let p = paths.emulators_dir().join(id).join(&i.exe);
    p.is_file().then_some(p)
}

/// Installs Legendary or gogdl from the catalogue when it is missing.
pub fn ensure_tool(
    paths: &AppPaths,
    http: &dyn gu_http::Http,
    id: &str,
) -> anyhow::Result<PathBuf> {
    if let Some(p) = tool_exe(paths, id) {
        return Ok(p);
    }
    install_tool(paths, http, id)?;
    tool_exe(paths, id).ok_or_else(|| anyhow::anyhow!("{id} is not installed"))
}
