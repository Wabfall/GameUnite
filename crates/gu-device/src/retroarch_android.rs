//! RetroArch on Android: what must be there before a game starts in it.
//!
//! The Play Store version ships each core as a part of the app, which Android lists, and never
//! opens files by path. The version of its site opens files by path once the player allowed it.
//! Both load the cores of their private folder, which they share through Android's documents:
//! allowed once, GameUnite lists them and adds the missing ones itself. Both understand a folder
//! handed over by another app (`saf://`), so no permission is needed for the games themselves.

use gu_launcher::AppAccess;

/// A core RetroArch does not have (`known`), or that GameUnite cannot see: asked once.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("RetroArch needs its core {label}")]
pub struct CoreMissing {
    pub core: String,
    /// The core as RetroArch lists it, close enough to find it ("Snes9x - Current").
    pub label: String,
    pub known: bool,
}

/// The core of an Android RetroArch command (`snes9x` for `…/snes9x_libretro_android.so`).
pub fn core_of(template: &str) -> Option<&str> {
    let path = template
        .split_whitespace()
        .find_map(|w| w.strip_prefix("%EXTRA_LIBRETRO%="))?;
    let file = path.rsplit('/').next().unwrap_or(path);
    Some(file.strip_suffix("_libretro_android.so").unwrap_or(file))
}

/// Play Store parts are named with underscores only (`core_bsnes_jg`).
fn same_core(a: &str, b: &str) -> bool {
    a.replace('-', "_")
        .eq_ignore_ascii_case(&b.replace('-', "_"))
}

fn contains(cores: &[String], core: &str) -> bool {
    cores.iter().any(|c| same_core(c, core))
}

/// `Some(false)`: RetroArch says it does not have this core. `None`: it does not say.
pub fn has_core(access: Option<&AppAccess>, core: &str) -> Option<bool> {
    Some(contains(access?.cores.as_deref()?, core))
}

/// Stops a launch that would only open RetroArch's menu, or a black screen. `confirmed`: cores
/// the player said are installed.
pub fn check_core(
    template: &str,
    label: Option<&str>,
    access: Option<&AppAccess>,
    confirmed: &[String],
) -> Result<(), CoreMissing> {
    let Some(core) = core_of(template) else {
        return Ok(());
    };
    let known = match has_core(access, core) {
        Some(true) => return Ok(()),
        Some(false) => true,
        None if contains(confirmed, core) => return Ok(()),
        None => false,
    };
    Err(CoreMissing {
        core: core.to_string(),
        label: label.unwrap_or(core).to_string(),
        known,
    })
}

/// Downloads a core from the buildbot into `tmp`, then hands the file over to `put`, which places
/// it in RetroArch's folder. `library`: the processor this RetroArch runs as.
pub fn install_core(
    http: &dyn gu_http::Http,
    library: &str,
    core: &str,
    tmp: &std::path::Path,
    put: &dyn Fn(&str, &std::path::Path) -> Result<(), String>,
) -> Result<(), String> {
    let base = gu_install::cores::android_buildbot(library)
        .ok_or_else(|| format!("no cores for {library}"))?;
    let name = format!("{core}_libretro_android.so");
    let file = gu_install::cores::install_core_from(http, &base, &name, tmp)?;
    let put = put(&name, &file);
    let _ = std::fs::remove_file(&file);
    put
}

/// RetroArch's own name for a document of a folder GameUnite was given: `saf://<tree>/<path>`.
/// Only for Android's storage, whose document ids are paths.
pub fn tree_path(document: &str) -> Option<String> {
    let (tree, id) = document.split_once("/document/")?;
    let (authority, tree_id) = tree.split_once("/tree/")?;
    if authority != "content://com.android.externalstorage.documents" {
        return None;
    }
    let (tree_id, id) = (
        gu_core::storage::percent_decode(tree_id),
        gu_core::storage::percent_decode(id),
    );
    let path = id.strip_prefix(&tree_id)?;
    // `primary:` is a whole volume, `primary:ROMs` a folder.
    let path = match path.strip_prefix('/') {
        Some(p) => p,
        None if tree_id.ends_with(':') => path,
        None => return None,
    };
    let tree = tree.replace('%', "%25").replace('/', "%2F");
    Some(format!("saf://{tree}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNES: &str = "%EMULATOR_RETROARCH% %EXTRA_CONFIGFILE%=/x/retroarch.cfg \
        %EXTRA_LIBRETRO%=%INTERNALDATA%/%ANDROIDPACKAGE%/cores/bsnes-jg_libretro_android.so \
        %EXTRA_ROM%=%ROM%";

    fn access(cores: Option<&[&str]>) -> AppAccess {
        AppAccess {
            reads_files: false,
            cores: cores.map(|c| c.iter().map(|x| x.to_string()).collect()),
        }
    }

    #[test]
    fn the_play_store_version_says_which_cores_it_has() {
        let has = access(Some(&["bsnes_jg", "mgba"]));
        let has_not = access(Some(&["mgba"]));
        assert_eq!(core_of(SNES), Some("bsnes-jg"));
        assert_eq!(check_core(SNES, Some("bsnes-jg"), Some(&has), &[]), Ok(()));
        let e =
            check_core(SNES, Some("bsnes-jg"), Some(&has_not), &["bsnes-jg".into()]).unwrap_err();
        assert!(e.known, "its word counts more than an old answer");
    }

    #[test]
    fn a_core_nobody_can_see_is_asked_once() {
        let silent = access(None);
        let e = check_core(SNES, Some("bsnes-jg"), Some(&silent), &[]).unwrap_err();
        assert_eq!((e.core.as_str(), e.known), ("bsnes-jg", false));
        assert_eq!(
            check_core(SNES, None, Some(&silent), &["bsnes-jg".into()]),
            Ok(())
        );
        assert_eq!(
            check_core("%EMULATOR_DOLPHIN% %DATA%=%ROM%", None, None, &[]),
            Ok(())
        );
    }

    #[test]
    fn a_missing_core_is_downloaded_then_handed_over_whole() {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file(
            "mesen_libretro_android.so",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(b"core").unwrap();
        let zip = zip.finish().unwrap().into_inner();
        let http = gu_http::FakeHttp::new();
        http.on("arm64-v8a/mesen_libretro_android.so.zip", 200, zip);
        let tmp = tempfile::tempdir().unwrap();
        let got = std::cell::RefCell::new(Vec::new());
        let put = |name: &str, file: &std::path::Path| {
            got.borrow_mut()
                .push((name.to_string(), std::fs::read(file).unwrap()));
            Ok(())
        };
        install_core(&http, "arm64", "mesen", tmp.path(), &put).unwrap();
        assert_eq!(
            got.into_inner(),
            vec![("mesen_libretro_android.so".to_string(), b"core".to_vec())]
        );
        assert_eq!(
            std::fs::read_dir(tmp.path()).unwrap().count(),
            0,
            "no copy kept"
        );
        // A core the buildbot does not have, a processor it does not serve: said, nothing put.
        let never = |_: &str, _: &std::path::Path| -> Result<(), String> { panic!("put") };
        assert!(install_core(&http, "arm64", "nope", tmp.path(), &never).is_err());
        assert!(install_core(&http, "mips", "mesen", tmp.path(), &never).is_err());
    }

    #[test]
    fn a_document_gets_the_name_retroarch_gives_it() {
        let root = "content://com.android.externalstorage.documents/tree/primary%3AROMs";
        assert_eq!(
            tree_path(&format!(
                "{root}/document/primary%3AROMs%2Fsnes%2FA%20(USA)%2050%25.sfc"
            ))
            .as_deref(),
            Some(
                "saf://content:%2F%2Fcom.android.externalstorage.documents%2Ftree%2F\
                 primary%253AROMs/snes/A (USA) 50%.sfc"
            )
        );
        // A whole card.
        assert_eq!(
            tree_path(
                "content://com.android.externalstorage.documents/tree/1234-5678%3A/document/\
                 1234-5678%3Asnes%2FA.sfc"
            )
            .as_deref(),
            Some(
                "saf://content:%2F%2Fcom.android.externalstorage.documents%2Ftree%2F\
                 1234-5678%253A/snes/A.sfc"
            )
        );
        // Another provider's ids say nothing of a path.
        assert_eq!(tree_path("content://cloud/tree/a/document/a%2Fb"), None);
        assert_eq!(
            tree_path(&format!("{root}/document/primary%3AROMs2%2FA.sfc")),
            None
        );
    }
}
