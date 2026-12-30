//! melonDS (`melonDS.toml`). Its own renderer keeps the 192 lines of the console: the one of the
//! graphics card can draw more.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    /// `renderer3D_OpenGL` in melonDS's `Config.h`.
    const OPENGL: i64 = 1;
    let f = ctx.factor();
    vec![
        set(
            "main",
            &["3D", "Renderer"],
            Value::Int(OPENGL),
            "carte graphique",
        ),
        set(
            "main",
            &["3D", "GL", "ScaleFactor"],
            Value::Int(f as i64),
            format!("définition ×{f}"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn the_graphics_card_draws_for_the_screen() {
        let (_d, det) = det("melonDS.exe", &[]);
        let i = intents(&ctx_for(&det, "nds", 1080, Tier::High));
        assert_eq!(value(&i, &["3D", "Renderer"]).as_deref(), Some("1"));
        assert_eq!(
            value(&i, &["3D", "GL", "ScaleFactor"]).as_deref(),
            Some("6")
        );
    }
}
