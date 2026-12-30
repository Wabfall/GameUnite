//! mGBA (`config.ini`, `[ports.qt]`): the console's picture keeps its shape, and the renderer of
//! the graphics card draws rotated and scaled sprites at the screen's definition.

use super::{set, QualityCtx};
use crate::tier::Tier;
use gu_emu::{Intent, Value};

const LINES: u32 = 160;

/// `videoScale`: how many times the Game Boy Advance's own definition.
fn scale(height: u32, tier: Tier) -> u32 {
    let most = [2, 4, 6, 8][tier as usize];
    height.div_ceil(LINES).clamp(1, most)
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let main = |key: &str, value: i64, why: String| {
        set("main", &["ports.qt", key], Value::Int(value), why)
    };
    let n = scale(ctx.display.height, ctx.tier);
    vec![
        main("lockAspectRatio", 1, "proportions de la console".into()),
        main("hwaccelVideo", 1, "carte graphique".into()),
        main("videoScale", i64::from(n), format!("définition ×{n}")),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[test]
    fn the_scale_follows_the_screen_and_the_tier() {
        assert_eq!(scale(800, Tier::VeryHigh), 5);
        assert_eq!(scale(1080, Tier::VeryHigh), 7);
        assert_eq!(scale(2160, Tier::VeryHigh), 8);
        assert_eq!(scale(2160, Tier::Light), 2);
        assert_eq!(scale(100, Tier::High), 1);
        let (_d, det) = det("mGBA.exe", &["portable.ini"]);
        let i = intents(&ctx_for(&det, "gba", 1080, Tier::High));
        assert_eq!(value(&i, &["ports.qt", "videoScale"]).as_deref(), Some("6"));
        assert_eq!(
            value(&i, &["ports.qt", "lockAspectRatio"]).as_deref(),
            Some("1")
        );
    }
}
