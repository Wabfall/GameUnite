//! Maintenance: rewrites catalog/emulators.json from catalog/sources.toml.
//! Run from the repository root: `cargo run -p gu-install --bin catalog-refresh`.
//! With emulator ids after `--`, only those are read again.
//! Then read the diff (new versions, hashes) before committing. `GITHUB_TOKEN` avoids GitHub's
//! limit for those who give no name.

use gu_install::catalog::Catalog;
use gu_install::refresh::{merge_previous, refresh, Sources};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut sources: Sources = toml::from_str(&std::fs::read_to_string("catalog/sources.toml")?)?;
    let only: Vec<String> = std::env::args().skip(1).collect();
    if let Some(unknown) = only.iter().find(|id| !sources.contains_key(*id)) {
        return Err(format!("{unknown} is not in catalog/sources.toml").into());
    }
    if !only.is_empty() {
        sources.retain(|id, _| only.contains(id));
    }
    let old: Catalog = serde_json::from_str(&std::fs::read_to_string("catalog/emulators.json")?)?;
    let http = gu_http::ReqwestHttp::new()?.with_github_token(std::env::var("GITHUB_TOKEN").ok());
    let (new, errors) = refresh(&sources, &http, old.catalog_version + 1);
    for e in &errors {
        eprintln!("warning: {e} (previous entry kept)");
    }
    let cat = merge_previous(new, &old);
    let problems = cat.validate();
    if !problems.is_empty() {
        for p in &problems {
            eprintln!("error: {p}");
        }
        return Err("catalogue invalid: nothing written".into());
    }
    std::fs::write(
        "catalog/emulators.json",
        serde_json::to_string_pretty(&cat)? + "\n",
    )?;
    println!(
        "catalog/emulators.json: version {}, {} emulators",
        cat.catalog_version,
        cat.emulators.len()
    );
    Ok(())
}
