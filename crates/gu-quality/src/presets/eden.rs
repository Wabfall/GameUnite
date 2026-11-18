//! Eden (`qt-config.ini`). `resolution_setup`: 6 = 2x, 7 = 3x (verified in ref-configs); 2 = 1x.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

fn setup_value(factor: u32) -> i64 {
    match factor {
        0 | 1 => 2,
        2 => 6,
        _ => 7,
    }
}

/// Eden's pad shortcuts that end or restart the game. Through Moonlight, its
/// Start + Select + L + R combo reads as R + Plus + Minus ("Restart Emulation"), and Home is
/// the client's guide button ("Exit Eden" = Home + Minus): Mario Kart restarted or Eden
/// closed in the middle of a race. GameUnite's own exit combo closes the game instead.
const RISKY_SHORTCUTS: &[&str] = &["Restart%20Emulation", "Exit%20Eden", "Stop%20Emulation"];

fn no_risky_shortcuts() -> Vec<Intent> {
    RISKY_SHORTCUTS
        .iter()
        .flat_map(|name| {
            let key = format!(r"Shortcuts\Main%20Window\{name}\Controller_KeySeq");
            [
                set(
                    "main",
                    &["UI", key.as_str()],
                    Value::str(""),
                    "raccourci manette retiré",
                ),
                set(
                    "main",
                    &["UI", format!(r"{key}\default").as_str()],
                    Value::str("false"),
                    "valeur prise en compte",
                ),
            ]
        })
        .collect()
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    let mut out = vec![
        set(
            "main",
            &["Renderer", "resolution_setup"],
            Value::Int(setup_value(f)),
            format!("définition ×{f}"),
        ),
        set(
            "main",
            &["Renderer", "resolution_setup\\default"],
            Value::str("false"),
            "valeur prise en compte",
        ),
    ];
    out.extend(no_risky_shortcuts());
    out
}

#[cfg(test)]
mod tests {

    #[test]
    fn shortcuts_that_end_the_game_are_cleared() {
        let (_d, det) = det_dir("eden.exe", &["user"]);
        let i = intents(&ctx_for(&det, "switch", 1440, Tier::VeryHigh));
        let key = r"Shortcuts\Main%20Window\Restart%20Emulation\Controller_KeySeq";
        assert_eq!(value(&i, &["UI", key]).as_deref(), Some(""));
    }
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn eden_values_are_save_nas() {
        let (_d, det) = det_dir("eden.exe", &["user"]);
        let i = intents(&ctx_for(&det, "switch", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup"]).as_deref(),
            Some("7")
        );
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup\\default"]).as_deref(),
            Some("false")
        );
        let i = intents(&ctx_for(&det, "switch", 1080, Tier::High));
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup"]).as_deref(),
            Some("6")
        );
        let i = intents(&ctx_for(&det, "switch", 1080, Tier::Light));
        assert_eq!(
            value(&i, &["Renderer", "resolution_setup"]).as_deref(),
            Some("2")
        );
    }
}
