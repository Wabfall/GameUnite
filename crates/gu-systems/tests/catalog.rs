use gu_core::Platform;
use gu_systems::{Catalog, Kind};
use std::collections::HashSet;

#[test]
fn the_embedded_catalog_is_valid() {
    let c = Catalog::embedded();
    let mut ids = HashSet::new();
    let mut aliases = HashSet::new();
    for s in &c.systems {
        assert!(ids.insert(&s.id), "{} twice", s.id);
        assert!(
            !s.commands.values().all(Vec::is_empty) || s.id == "pcgames",
            "{} has no command on any platform",
            s.id
        );
        for e in &s.extensions {
            assert!(
                e.starts_with('.') && *e == e.to_lowercase(),
                "{}: extension {e}",
                s.id
            );
        }
        for a in s.aliases.iter().chain(std::iter::once(&s.id)) {
            let k = gu_systems::fold(a);
            assert!(
                aliases.insert(k.clone()) || gu_systems::fold(&s.id) == k,
                "alias {a} used twice"
            );
        }
        for cmd in s.commands.values().flatten() {
            if let Some(e) = &cmd.emulator {
                assert!(gu_emu::by_id(e).is_some(), "{}: unknown emulator {e}", s.id);
            }
        }
    }
}

#[test]
fn the_ids_of_the_old_tables_are_kept() {
    let c = Catalog::embedded();
    assert_eq!(c.get("snes").unwrap().ids.retroachievements, Some(3));
    assert_eq!(c.get("psx").unwrap().ids.retroachievements, Some(12));
    assert_eq!(c.get("gba").unwrap().kind, Kind::Handheld);
    assert!(c
        .by_alias("Nintendo - Super Nintendo Entertainment System")
        .is_some());
}

#[test]
fn windows_commands_are_unchanged_and_each_platform_has_its_own() {
    let c = Catalog::embedded();
    let snes = c.get("snes").unwrap();
    assert!(snes
        .commands_for(Platform::Windows)
        .iter()
        .any(|c| c.template.contains(".dll")));
    assert!(snes
        .commands_for(Platform::MacOs)
        .iter()
        .any(|c| c.template.contains(".dylib")));
    assert!(snes
        .commands_for(Platform::Linux)
        .iter()
        .any(|c| c.template.contains(".so")));
    assert!(!snes.commands_for(Platform::Android).is_empty());
}

#[test]
fn every_platform_has_find_rules() {
    for p in [
        Platform::Windows,
        Platform::MacOs,
        Platform::Linux,
        Platform::Android,
    ] {
        let rules = gu_esde::find_rules::parse_find_rules(gu_systems::find_rules_xml(p)).unwrap();
        assert!(rules.emulators.contains_key("RETROARCH"), "{p:?}");
    }
    let android =
        gu_esde::find_rules::parse_find_rules(gu_systems::find_rules_xml(Platform::Android))
            .unwrap();
    assert!(android.emulators["RETROARCH"]
        .iter()
        .any(|r| r.kind == gu_esde::find_rules::RuleKind::AndroidPackage));
}
