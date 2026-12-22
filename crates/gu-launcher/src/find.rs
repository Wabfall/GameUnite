//! Emulator and core search with ES-DE's find rules.

use crate::{HostEnv, LaunchError};
use gu_core::arch::{self, Arch};
use gu_esde::find_rules::{FindRules, RuleKind};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub path: PathBuf,
    /// Arguments the rule entry adds after `path|…` (Flatpak's `flatpak run --command=…`).
    pub args: Option<String>,
    /// Rule that matched, e.g. `staticpath: %ESPATH%\…\retroarch.exe`.
    pub rule: String,
}

/// ES-DE writes `path|arguments` in an entry when the program needs arguments (Flatpak
/// commands that differ from the export name).
fn split_entry(entry: &str) -> (&str, Option<&str>) {
    match entry.split_once('|') {
        Some((path, args)) => (path, Some(args)),
        None => (entry, None),
    }
}

fn expand(entry: &str, espath: Option<&Path>, home: Option<&Path>) -> Option<String> {
    let mut s = entry.to_string();
    if s.contains("%ESPATH%") {
        s = s.replace("%ESPATH%", &espath?.to_string_lossy());
    }
    if s.starts_with('~') {
        let rest = s[1..].trim_start_matches('/');
        s = home?.join(rest).to_string_lossy().into_owned();
    }
    if s.contains("$HOME") {
        s = s.replace("$HOME", &home?.to_string_lossy());
    }
    Some(s)
}

pub fn find_emulator(
    rules: &FindRules,
    name: &str,
    espath: Option<&Path>,
    env: &dyn HostEnv,
) -> Result<Found, LaunchError> {
    let key = name.to_uppercase();
    let list = rules
        .emulators
        .get(&key)
        .ok_or_else(|| LaunchError::NoRuleForEmulator(key.clone()))?;
    let mut tried = Vec::new();
    for rule in list {
        for entry in &rule.entries {
            let (target, extra) = split_entry(entry);
            let hit = match rule.kind {
                RuleKind::WinRegistryPath => {
                    tried.push(format!("registry App Paths {target}"));
                    env.registry_app_path(target).filter(|p| env.exists(p))
                }
                RuleKind::WinRegistryValue => {
                    tried.push(format!("registry value {target}"));
                    env.registry_value(target)
                        .map(PathBuf::from)
                        .filter(|p| env.exists(p))
                }
                RuleKind::SystemPath => {
                    tried.push(format!("PATH {target}"));
                    env.which(target)
                }
                RuleKind::StaticPath => {
                    let Some(p) = expand(target, espath, env.home().as_deref()) else {
                        tried.push(format!("{target} (ES-DE folder unknown)"));
                        continue;
                    };
                    tried.push(p.clone());
                    if p.contains('*') {
                        env.glob(&p).into_iter().next()
                    } else {
                        Some(PathBuf::from(&p)).filter(|p| env.exists(p))
                    }
                }
                RuleKind::AndroidPackage => {
                    let package = entry.split('/').next().unwrap_or(entry);
                    tried.push(format!("installed package {package}"));
                    env.installed_packages()
                        .iter()
                        .any(|installed| installed == package)
                        .then(|| PathBuf::from(entry))
                }
                RuleKind::CorePath => None,
            };
            if let Some(path) = hit {
                // A build for another processor (an ARM emulator on an Intel PC): look on.
                if let Some(built) = program_arch(&path).filter(|a| !a.runs_here()) {
                    tried.push(format!("{} ({built})", path.display()));
                    continue;
                }
                return Ok(Found {
                    path,
                    args: extra.map(str::to_string),
                    rule: format!("{}: {entry}", rule.kind.as_str()),
                });
            }
        }
    }
    Err(LaunchError::EmulatorNotFound { name: key, tried })
}

/// What the emulator at `path` runs as on this machine; `None` when its header says nothing
/// (a script, an Android package).
pub fn program_arch(path: &Path) -> Option<Arch> {
    let exe = crate::spawn::bundle_executable(path).unwrap_or_else(|| path.to_path_buf());
    arch::program_arch(&exe)
}

/// Every `corepath` folder of the rules, in order, for this emulator.
pub fn core_dirs(
    rules: &FindRules,
    name: &str,
    emulator: &Path,
    espath: Option<&Path>,
    env: &dyn HostEnv,
) -> Result<Vec<PathBuf>, LaunchError> {
    let key = name.to_uppercase();
    let list = rules
        .cores
        .get(&key)
        .ok_or(LaunchError::NoRuleForCore(key))?;
    let emudir = emulator
        .parent()
        .unwrap_or(Path::new(""))
        .to_string_lossy()
        .into_owned();
    Ok(list
        .iter()
        .filter(|r| r.kind == RuleKind::CorePath)
        .flat_map(|r| &r.entries)
        .filter_map(|entry| {
            expand(
                &entry.replace("%EMUPATH%", &emudir),
                espath,
                env.home().as_deref(),
            )
        })
        .map(PathBuf::from)
        .collect())
}

/// Full path of `file` in the first `corepath` folder that has it, built for the architecture
/// the emulator runs as.
pub fn find_core(
    rules: &FindRules,
    name: &str,
    emulator: &Path,
    file: &str,
    espath: Option<&Path>,
    env: &dyn HostEnv,
) -> Result<PathBuf, LaunchError> {
    let runs = program_arch(emulator);
    let mut tried = Vec::new();
    let mut other = None;
    for dir in core_dirs(rules, name, emulator, espath, env)? {
        let candidate = dir.join(file);
        tried.push(candidate.to_string_lossy().into_owned());
        if !env.exists(&candidate) {
            continue;
        }
        match runs {
            Some(runs) if !arch::loads_in(&candidate, runs) => {
                other.get_or_insert((candidate, runs));
            }
            _ => return Ok(candidate),
        }
    }
    if let Some((core, runs)) = other {
        let built = arch::archs(&core).unwrap_or_default();
        return Err(LaunchError::CoreArchitecture {
            file: file.to_string(),
            core: built
                .iter()
                .map(|a| a.name())
                .collect::<Vec<_>>()
                .join(" + "),
            emulator: "RetroArch".into(),
            runs,
        });
    }
    Err(LaunchError::CoreNotFound {
        name: name.to_uppercase(),
        file: file.to_string(),
        tried,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gu_esde::find_rules::parse_find_rules;
    use std::collections::{HashMap, HashSet};

    fn elf(machine: u16) -> Vec<u8> {
        let mut v = vec![0u8; 64];
        v[..4].copy_from_slice(b"\x7fELF");
        v[18..20].copy_from_slice(&machine.to_le_bytes());
        v
    }

    /// The header number (ELF) of this machine's architecture.
    fn host_elf() -> u16 {
        match Arch::host() {
            Arch::Arm64 => 183,
            _ => 62,
        }
    }

    #[test]
    fn a_core_of_another_architecture_is_passed_over_then_named() {
        let tmp = tempfile::tempdir().unwrap();
        let (exe, a, b) = (
            tmp.path().join("retroarch"),
            tmp.path().join("a"),
            tmp.path().join("b"),
        );
        std::fs::write(&exe, elf(host_elf())).unwrap();
        for d in [&a, &b] {
            std::fs::create_dir_all(d).unwrap();
        }
        // PowerPC: nobody's architecture here.
        std::fs::write(a.join("snes9x_libretro.so"), elf(21)).unwrap();
        let mut rules = FindRules::default();
        rules.cores.insert(
            "RETROARCH".into(),
            vec![gu_esde::find_rules::Rule {
                kind: RuleKind::CorePath,
                entries: vec![
                    a.to_string_lossy().into_owned(),
                    b.to_string_lossy().into_owned(),
                ],
            }],
        );
        let find = || {
            find_core(
                &rules,
                "RETROARCH",
                &exe,
                "snes9x_libretro.so",
                None,
                &crate::RealEnv,
            )
        };
        match find() {
            Err(LaunchError::CoreArchitecture { runs, .. }) => assert_eq!(runs, Arch::host()),
            other => panic!("{other:?}"),
        }
        std::fs::write(b.join("snes9x_libretro.so"), elf(host_elf())).unwrap();
        assert_eq!(find().unwrap(), b.join("snes9x_libretro.so"));
    }

    #[test]
    fn a_build_for_another_processor_is_passed_over() {
        let foreign = match Arch::host() {
            // Windows and macOS on ARM translate Intel programs, Linux does not.
            Arch::Arm64 if cfg!(target_os = "linux") => 62,
            Arch::Arm64 => return,
            _ => 183,
        };
        let tmp = tempfile::tempdir().unwrap();
        let (bad, good) = (tmp.path().join("bad"), tmp.path().join("good"));
        std::fs::write(&bad, elf(foreign)).unwrap();
        std::fs::write(&good, elf(host_elf())).unwrap();
        let mut rules = FindRules::default();
        rules.emulators.insert(
            "PCSX2".into(),
            vec![gu_esde::find_rules::Rule {
                kind: RuleKind::StaticPath,
                entries: vec![
                    bad.to_string_lossy().into_owned(),
                    good.to_string_lossy().into_owned(),
                ],
            }],
        );
        let found = find_emulator(&rules, "PCSX2", None, &crate::RealEnv).unwrap();
        assert_eq!(found.path, good);
    }

    #[derive(Default)]
    pub struct FakeEnv {
        pub files: HashSet<PathBuf>,
        pub app_paths: HashMap<String, PathBuf>,
        pub values: HashMap<String, String>,
        pub path_dirs: Vec<PathBuf>,
        pub home: Option<PathBuf>,
        pub installed: HashSet<String>,
    }

    impl FakeEnv {
        pub fn with_files(files: &[&str]) -> Self {
            Self {
                files: files.iter().map(PathBuf::from).collect(),
                ..Self::default()
            }
        }

        pub fn home(home: &str) -> Self {
            Self {
                home: Some(PathBuf::from(home)),
                ..Self::default()
            }
        }
    }

    impl HostEnv for FakeEnv {
        fn registry_app_path(&self, exe: &str) -> Option<PathBuf> {
            self.app_paths.get(exe).cloned()
        }
        fn registry_value(&self, entry: &str) -> Option<String> {
            self.values.get(entry).cloned()
        }
        fn which(&self, exe: &str) -> Option<PathBuf> {
            self.path_dirs
                .iter()
                .map(|d| d.join(exe))
                .find(|p| self.files.contains(p))
        }
        fn home(&self) -> Option<PathBuf> {
            self.home.clone()
        }
        fn exists(&self, path: &Path) -> bool {
            self.files.contains(path)
        }
        fn glob(&self, pattern: &str) -> Vec<PathBuf> {
            let pat = glob::Pattern::new(pattern).unwrap();
            let mut v: Vec<_> = self
                .files
                .iter()
                .filter(|f| pat.matches_path(f))
                .cloned()
                .collect();
            v.sort();
            v
        }
        fn installed_packages(&self) -> Vec<String> {
            self.installed.iter().cloned().collect()
        }
    }

    pub const RULES: &str = r#"<ruleList>
    <emulator name="RETROARCH">
        <rule type="winregistrypath"><entry>retroarch.exe</entry></rule>
        <rule type="staticpath"><entry>%ESPATH%\Emulators\RetroArch\retroarch.exe</entry></rule>
    </emulator>
    <core name="RETROARCH"><rule type="corepath"><entry>%EMUPATH%\cores</entry></rule></core>
    <emulator name="PCSX2"><rule type="staticpath"><entry>%ESPATH%\Emulators\PCSX2\pcsx2-qt*.exe</entry></rule></emulator>
    <emulator name="STEAM"><rule type="winregistryvalue"><entry>SOFTWARE\Valve\Steam\SteamExe</entry></rule></emulator>
    <emulator name="OS-SHELL"><rule type="systempath"><entry>cmd.exe</entry></rule></emulator>
</ruleList>"#;

    #[test]
    fn rules_are_tried_in_order() {
        let rules = parse_find_rules(RULES).unwrap();
        let es = Path::new(r"C:\ES");
        let mut env = FakeEnv::with_files(&[
            r"C:\ES\Emulators\RetroArch\retroarch.exe",
            r"C:\RA\retroarch.exe",
        ]);
        let f = find_emulator(&rules, "retroarch", Some(es), &env).unwrap();
        assert_eq!(
            f.path,
            Path::new(r"C:\ES\Emulators\RetroArch\retroarch.exe")
        );
        assert!(f.rule.starts_with("staticpath"));

        env.app_paths.insert(
            "retroarch.exe".into(),
            PathBuf::from(r"C:\RA\retroarch.exe"),
        );
        let f = find_emulator(&rules, "RETROARCH", Some(es), &env).unwrap();
        assert_eq!(
            f.path,
            Path::new(r"C:\RA\retroarch.exe"),
            "registry rule comes first"
        );
    }

    // Registry, `cmd.exe` and `.dll` cores: Windows only (macOS cores: `command::unix_tests`).
    #[cfg(windows)]
    #[test]
    fn glob_registry_value_and_path() {
        let rules = parse_find_rules(RULES).unwrap();
        let mut env = FakeEnv::with_files(&[
            r"C:\ES\Emulators\PCSX2\pcsx2-qt-avx2.exe",
            r"C:\Steam\steam.exe",
            r"C:\Windows\System32\cmd.exe",
        ]);
        env.values.insert(
            r"SOFTWARE\Valve\Steam\SteamExe".into(),
            r"C:\Steam\steam.exe".into(),
        );
        env.path_dirs.push(PathBuf::from(r"C:\Windows\System32"));
        let es = Some(Path::new(r"C:\ES"));
        assert_eq!(
            find_emulator(&rules, "PCSX2", es, &env).unwrap().path,
            Path::new(r"C:\ES\Emulators\PCSX2\pcsx2-qt-avx2.exe")
        );
        assert_eq!(
            find_emulator(&rules, "STEAM", es, &env).unwrap().path,
            Path::new(r"C:\Steam\steam.exe")
        );
        assert_eq!(
            find_emulator(&rules, "OS-SHELL", es, &env).unwrap().path,
            Path::new(r"C:\Windows\System32\cmd.exe")
        );
    }

    #[test]
    fn not_found_lists_what_was_tried() {
        let rules = parse_find_rules(RULES).unwrap();
        let env = FakeEnv::default();
        match find_emulator(&rules, "RETROARCH", Some(Path::new(r"C:\ES")), &env) {
            Err(LaunchError::EmulatorNotFound { tried, .. }) => {
                assert_eq!(
                    tried,
                    vec![
                        "registry App Paths retroarch.exe".to_string(),
                        r"C:\ES\Emulators\RetroArch\retroarch.exe".to_string(),
                    ]
                );
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            find_emulator(&rules, "NOPE", None, &env),
            Err(LaunchError::NoRuleForEmulator(_))
        ));
    }

    #[test]
    fn expands_home_in_static_paths() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH"><rule type="staticpath">
                <entry>~/Applications/RetroArch.app/Contents/MacOS/RetroArch</entry>
                <entry>$HOME/Applications/Other</entry>
            </rule></emulator></ruleList>"#,
        )
        .unwrap();
        let home = Path::new("/Users/u");
        let mut env = FakeEnv::with_files(&["/Users/u/Applications/Other"]);
        env.home = Some(home.to_path_buf());
        assert_eq!(
            find_emulator(&rules, "RETROARCH", None, &env).unwrap().path,
            Path::new("/Users/u/Applications/Other")
        );
        env.files
            .insert(home.join("Applications/RetroArch.app/Contents/MacOS/RetroArch"));
        assert_eq!(
            find_emulator(&rules, "RETROARCH", None, &env).unwrap().path,
            home.join("Applications/RetroArch.app/Contents/MacOS/RetroArch")
        );
    }

    #[test]
    fn linux_rules_find_flatpaks_and_appimages() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH">
        <rule type="systempath"><entry>retroarch</entry><entry>org.libretro.RetroArch</entry></rule>
        <rule type="staticpath"><entry>/var/lib/flatpak/exports/bin/org.libretro.RetroArch</entry>
          <entry>~/.local/share/flatpak/exports/bin/org.libretro.RetroArch</entry>
          <entry>~/Applications/RetroArch-Linux*.AppImage</entry></rule></emulator></ruleList>"#,
        )
        .unwrap();
        let mut env = FakeEnv::home("/home/u");
        env.files
            .insert("/home/u/.local/share/flatpak/exports/bin/org.libretro.RetroArch".into());
        let f = find_emulator(&rules, "RETROARCH", None, &env).unwrap();
        assert_eq!(
            f.path,
            PathBuf::from("/home/u/.local/share/flatpak/exports/bin/org.libretro.RetroArch")
        );

        let mut env = FakeEnv::home("/home/u");
        env.files
            .insert("/home/u/Applications/RetroArch-Linux-x86_64.AppImage".into());
        let f = find_emulator(&rules, "RETROARCH", None, &env).unwrap();
        assert!(f.path.ends_with("RetroArch-Linux-x86_64.AppImage"));
    }

    #[test]
    fn linux_rules_keep_flatpak_arguments_after_the_bar() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="MEDNAFEN"><rule type="staticpath">
              <entry>~/.local/share/flatpak/exports/bin/com.github.AmatCoder.mednaffe|flatpak run --command=mednafen com.github.AmatCoder.mednaffe</entry>
            </rule></emulator></ruleList>"#,
        )
        .unwrap();
        let mut env = FakeEnv::home("/home/u");
        env.files.insert(
            "/home/u/.local/share/flatpak/exports/bin/com.github.AmatCoder.mednaffe".into(),
        );
        let f = find_emulator(&rules, "MEDNAFEN", None, &env).unwrap();
        assert_eq!(
            f.path,
            PathBuf::from("/home/u/.local/share/flatpak/exports/bin/com.github.AmatCoder.mednaffe")
        );
        assert_eq!(
            f.args.as_deref(),
            Some("flatpak run --command=mednafen com.github.AmatCoder.mednaffe")
        );
    }

    #[test]
    fn android_package_rules_match_installed_packages() {
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH">
                <rule type="androidpackage">
                    <entry>com.retroarch.aarch64/com.retroarch.browser.retroactivity.RetroActivityFuture</entry>
                    <entry>com.retroarch/com.retroarch.browser.retroactivity.RetroActivityFuture</entry>
                </rule>
            </emulator></ruleList>"#,
        )
        .unwrap();
        let mut env = FakeEnv::default();
        env.installed.insert("com.retroarch".into());
        let found = find_emulator(&rules, "RETROARCH", None, &env).unwrap();
        assert_eq!(
            found.path,
            Path::new("com.retroarch/com.retroarch.browser.retroactivity.RetroActivityFuture")
        );
        assert_eq!(
            found.rule,
            "androidpackage: com.retroarch/com.retroarch.browser.retroactivity.RetroActivityFuture"
        );

        let mut env = FakeEnv::default();
        env.installed.insert("org.ppsspp.ppsspp".into());
        let rules = parse_find_rules(
            r#"<ruleList><emulator name="PPSSPP"><rule type="androidpackage">
                <entry>org.ppsspp.ppsspp</entry>
            </rule></emulator></ruleList>"#,
        )
        .unwrap();
        let found = find_emulator(&rules, "PPSSPP", None, &env).unwrap();
        assert_eq!(found.path, Path::new("org.ppsspp.ppsspp"));
        assert_eq!(found.rule, "androidpackage: org.ppsspp.ppsspp");

        env.installed.clear();
        assert!(matches!(
            find_emulator(&rules, "PPSSPP", None, &env),
            Err(LaunchError::EmulatorNotFound { .. })
        ));
    }

    // Registry, `cmd.exe` and `.dll` cores: Windows only (macOS cores: `command::unix_tests`).
    #[cfg(windows)]
    #[test]
    fn finds_core_next_to_emulator() {
        let rules = parse_find_rules(RULES).unwrap();
        let env = FakeEnv::with_files(&[r"C:\RA\cores\snes9x_libretro.dll"]);
        let core = find_core(
            &rules,
            "RETROARCH",
            Path::new(r"C:\RA\retroarch.exe"),
            "snes9x_libretro.dll",
            None,
            &env,
        )
        .unwrap();
        assert_eq!(core, Path::new(r"C:\RA\cores\snes9x_libretro.dll"));
        assert!(matches!(
            find_core(
                &rules,
                "RETROARCH",
                Path::new(r"C:\RA\retroarch.exe"),
                "missing.dll",
                None,
                &env
            ),
            Err(LaunchError::CoreNotFound { .. })
        ));
    }
}
