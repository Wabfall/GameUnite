//! One setting changed by its path in `settings.json` (`launch.killAfterS`): checked by the
//! Rust types and `validate`, with what the application must redo afterwards.

use crate::settings::{validate, Settings};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Gamepad profiles, exit buttons, Nintendo swap.
    Input,
    /// The `Run` value of "Start with Windows".
    Autostart,
    /// Sources or consoles changed: import again.
    Reimport,
    /// Kid mode rules.
    Restriction,
    /// The remote host server starts, stops or restarts.
    Remote,
}

/// Changed only through the code dialogs (spec §8).
const LOCKED: [&str; 2] = ["interface.mode", "interface.code"];

/// Path (or prefix ending with `.`) → effect.
const EFFECTS: [(&str, Effect); 12] = [
    ("input.", Effect::Input),
    ("interface.startWithWindows", Effect::Autostart),
    ("library.hiddenSystems", Effect::Reimport),
    ("library.systemOrder", Effect::Reimport),
    ("library.showHiddenGames", Effect::Restriction),
    ("pcGames.", Effect::Reimport),
    ("androidApps.", Effect::Reimport),
    ("romDir", Effect::Reimport),
    ("esdeDataDir", Effect::Reimport),
    ("esdeInstallDir", Effect::Reimport),
    ("kid.", Effect::Restriction),
    ("remote.", Effect::Remote),
];

fn under(path: &str, p: &str) -> bool {
    if p.ends_with('.') {
        path.starts_with(p)
    } else {
        path == p || path.starts_with(&format!("{p}."))
    }
}

pub fn effects(path: &str) -> Vec<Effect> {
    EFFECTS
        .iter()
        .filter(|(p, _)| under(path, p))
        .map(|(_, e)| *e)
        .collect()
}

/// Replaces the value at `path` (keys separated by dots). Every key must already exist: a
/// table such as `input.keyboard` is replaced whole.
pub fn set_path(root: &mut Value, path: &str, value: Value) -> Result<(), &'static str> {
    let keys: Vec<&str> = path.split('.').collect();
    if keys.iter().any(|k| k.is_empty()) {
        return Err("setting_unknown");
    }
    let (last, parents) = keys.split_last().ok_or("setting_unknown")?;
    let mut cur = root;
    for k in parents {
        cur = cur.get_mut(*k).ok_or("setting_unknown")?;
    }
    let obj = cur.as_object_mut().ok_or("setting_unknown")?;
    if !obj.contains_key(*last) {
        return Err("setting_unknown");
    }
    obj.insert((*last).to_string(), value);
    Ok(())
}

/// The settings with one value changed, and what to redo. Refusals: `setting_locked`,
/// `setting_unknown`, `setting_invalid:<path>`.
pub fn apply_setting(
    cur: &Settings,
    path: &str,
    value: Value,
) -> Result<(Settings, Vec<Effect>), String> {
    if LOCKED.iter().any(|l| under(path, l)) {
        return Err("setting_locked".into());
    }
    let mut json = serde_json::to_value(cur).map_err(|e| e.to_string())?;
    set_path(&mut json, path, value).map_err(String::from)?;
    let next: Settings =
        serde_json::from_value(json).map_err(|_| format!("setting_invalid:{path}"))?;
    validate(&next)?;
    Ok((next, effects(path)))
}

/// Default settings, keeping the mode and its code (a reset never leaves Kiosk or Kid mode).
pub fn reset(cur: &Settings) -> Settings {
    let mut s = Settings::default();
    s.interface.mode = cur.interface.mode;
    s.interface.code = cur.interface.code.clone();
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::UiMode;
    use serde_json::json;

    #[test]
    fn a_game_added_by_hand_reimports_and_lists_as_a_pc_game() {
        let value = serde_json::json!([{
            "id": "g1",
            "name": "Dofus 3",
            "target": "zaap://app/dofus",
            "args": [],
            "startDir": null
        }]);
        let (next, effects) =
            apply_setting(&Settings::default(), "pcGames.customGames", value).unwrap();
        assert_eq!(effects, vec![Effect::Reimport]);
        let games = next.pc_games.custom();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].key(), "custom:g1");
        assert_eq!(games[0].launch_uri, "zaap://app/dofus");
    }

    #[test]
    fn sets_a_value_by_path_with_its_effects() {
        let cur = Settings::default();
        let (s, fx) = apply_setting(&cur, "launch.killAfterS", json!(10)).unwrap();
        assert_eq!(s.launch.kill_after_s, 10);
        assert!(fx.is_empty());
        let (s, fx) = apply_setting(&cur, "input.exitButtons", json!(["lb", "rb"])).unwrap();
        assert_eq!(s.input.exit_buttons, vec!["lb", "rb"]);
        assert_eq!(fx, vec![Effect::Input]);
        let (_, fx) = apply_setting(&cur, "library.hiddenSystems", json!(["nes"])).unwrap();
        assert_eq!(fx, vec![Effect::Reimport]);
        let (_, fx) = apply_setting(&cur, "pcGames.steam", json!(false)).unwrap();
        assert_eq!(fx, vec![Effect::Reimport]);
        let (_, fx) = apply_setting(&cur, "androidApps.allApps", json!(true)).unwrap();
        assert_eq!(fx, vec![Effect::Reimport]);
        let (s, fx) = apply_setting(&cur, "romDir", json!("D:\\Games\\roms")).unwrap();
        assert_eq!(s.rom_dir.unwrap().to_string_lossy(), "D:\\Games\\roms");
        assert_eq!(fx, vec![Effect::Reimport]);
        let (_, fx) = apply_setting(&cur, "interface.startWithWindows", json!(true)).unwrap();
        assert_eq!(fx, vec![Effect::Autostart]);
        let (_, fx) = apply_setting(&cur, "kid.maxAge", json!(7)).unwrap();
        assert_eq!(fx, vec![Effect::Restriction]);
        let (_, fx) = apply_setting(&cur, "library.showHiddenGames", json!(true)).unwrap();
        assert_eq!(fx, vec![Effect::Restriction]);
        let (s, _) = apply_setting(&cur, "language", json!(null)).unwrap();
        assert_eq!(s.language, None);
    }

    #[test]
    fn refuses_unknown_paths_wrong_types_and_locked_settings() {
        let cur = Settings::default();
        let e = |p: &str, v| apply_setting(&cur, p, v).unwrap_err();
        assert_eq!(e("launch.nope", json!(1)), "setting_unknown");
        assert_eq!(e("launch..killAfterS", json!(1)), "setting_unknown");
        assert_eq!(e("launch.killAfterS.x", json!(1)), "setting_unknown");
        assert_eq!(
            e("launch.killAfterS", json!("six")),
            "setting_invalid:launch.killAfterS"
        );
        assert_eq!(
            e("display.density", json!("huge")),
            "setting_invalid:display.density"
        );
        assert_eq!(
            e("display.overscan", json!(9)),
            "setting_invalid:display.overscan"
        );
        assert_eq!(e("interface.mode", json!("full")), "setting_locked");
        assert_eq!(e("interface.code", json!([])), "setting_locked");
    }

    #[test]
    fn reset_keeps_the_mode_and_its_code() {
        let mut cur = Settings::default();
        cur.interface.mode = UiMode::Kid;
        cur.interface.code = vec!["up".into(), "up".into(), "down".into(), "accept".into()];
        cur.launch.kill_after_s = 30;
        let s = reset(&cur);
        assert_eq!(s.launch.kill_after_s, 6);
        assert_eq!(s.interface.mode, UiMode::Kid);
        assert_eq!(s.interface.code, cur.interface.code);
    }
}
