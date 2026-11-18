//! Archives into a folder, never outside it.

use crate::catalog::Archive;
use std::path::{Component, Path, PathBuf};

/// `base\rel` when `rel` stays inside `base`.
pub fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    let mut out = base.to_path_buf();
    for c in rel.components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (out != base).then_some(out)
}

/// Extracts `archive` into `dest`; returns the files written, relative to `dest`, with `/`.
pub fn extract(kind: Archive, archive: &Path, dest: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    match kind {
        Archive::Zip => extract_zip(archive, dest),
        Archive::SevenZ => extract_7z(archive, dest),
        Archive::Sfx => extract_sfx(archive, dest),
        Archive::Dmg => Err("dmg archives are installed by the macOS installer".into()),
        Archive::TarXz => Err("tar.xz archives are installed by the macOS installer".into()),
        Archive::Exe | Archive::AppImage => {
            let name = archive
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| "bad single-file asset name".to_string())?;
            std::fs::copy(archive, dest.join(name)).map_err(|e| e.to_string())?;
            Ok(vec![name.to_string()])
        }
    }
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<Vec<String>, String> {
    let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    // Check every name before writing anything, written with `/` as it is extracted below
    // (`..\x` is one plain name outside Windows, but `../x` once its `\` became `/`).
    for i in 0..z.len() {
        let e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.replace('\\', "/");
        safe_join(dest, &name).ok_or_else(|| format!("unsafe path in archive: {name}"))?;
    }
    let mut files = Vec::new();
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.replace('\\', "/");
        let out = safe_join(dest, &name).expect("checked above");
        if e.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut w).map_err(|e| e.to_string())?;
        files.push(name);
    }
    Ok(files)
}

fn extract_7z(archive: &Path, dest: &Path) -> Result<Vec<String>, String> {
    // sevenz-rust2 0.13 joins entry names without checking them: validate every path here.
    sevenz_rust2::decompress_file_with_extract_fn(archive, dest, |entry, reader, _path| {
        let out = safe_join(dest, entry.name()).ok_or_else(|| {
            sevenz_rust2::Error::Other(format!("unsafe path in archive: {}", entry.name()).into())
        })?;
        if entry.is_directory() {
            std::fs::create_dir_all(&out).map_err(sevenz_rust2::Error::from)?;
        } else {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p).map_err(sevenz_rust2::Error::from)?;
            }
            let mut w = std::fs::File::create(&out).map_err(sevenz_rust2::Error::from)?;
            std::io::copy(reader, &mut w).map_err(sevenz_rust2::Error::from)?;
        }
        Ok(true)
    })
    .map_err(|e| e.to_string())?;
    list_files(dest)
}

/// Self-extracting 7z archive: run it (its hash was checked) silently into `dest`.
fn extract_sfx(archive: &Path, dest: &Path) -> Result<Vec<String>, String> {
    let status = std::process::Command::new(archive)
        .arg("-y")
        .arg(format!("-o{}", dest.display()))
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("self-extracting archive failed: {status}"));
    }
    list_files(dest)
}

/// Every file under `dir`, relative, `/` separators.
pub fn list_files(dir: &Path) -> Result<Vec<String>, String> {
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
        for e in std::fs::read_dir(d)? {
            let p = e?.path();
            if p.is_dir() {
                walk(base, &p, out)?;
            } else if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out).map_err(|e| e.to_string())?;
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(entries: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (name, body) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap();
        (d, p)
    }

    #[test]
    fn extracts_a_zip_keeping_folders() {
        let (d, p) = zip_with(&[("Emu/emu.exe", b"x"), ("Emu/data/a.txt", b"y")]);
        let out = d.path().join("out");
        let files = extract(Archive::Zip, &p, &out).unwrap();
        assert_eq!(
            std::fs::read(out.join("Emu").join("emu.exe")).unwrap(),
            b"x"
        );
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn refuses_paths_that_leave_the_folder() {
        let (d, p) = zip_with(&[("../evil.exe", b"x")]);
        let out = d.path().join("out");
        assert!(extract(Archive::Zip, &p, &out).is_err());
        assert!(!d.path().join("evil.exe").exists());
    }

    #[test]
    fn refuses_backslash_paths_that_leave_the_folder() {
        // `\` separates folders on Windows only: elsewhere the name is checked as written
        // with `/`, the way it is extracted.
        let (d, p) = zip_with(&[("ok.txt", b"y"), ("..\\evil.exe", b"x")]);
        let out = d.path().join("out");
        assert!(extract(Archive::Zip, &p, &out).is_err());
        assert!(!d.path().join("evil.exe").exists());
        assert!(!out.join("ok.txt").exists(), "nothing is written");
    }

    #[test]
    fn safe_join_rules() {
        let base = Path::new(r"C:\out");
        assert!(safe_join(base, "a/b.txt").is_some());
        assert!(safe_join(base, "../x").is_none());
        // A drive is a path prefix on Windows only; elsewhere entry names have `/` (see `extract`).
        #[cfg(windows)]
        assert!(safe_join(base, r"C:\Windows\x").is_none());
        assert!(safe_join(base, "/abs").is_none());
    }
}
