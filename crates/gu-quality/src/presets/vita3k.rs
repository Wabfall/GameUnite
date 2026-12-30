//! Vita3K (`config.yml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set(
            "main",
            &["resolution-multiplier"],
            Value::Int(f as i64),
            format!("définition ×{f}"),
        ),
        set(
            "main",
            &["anisotropic-filtering"],
            Value::Int(if ctx.light() { 1 } else { 16 }),
            "filtrage anisotrope",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn the_picture_follows_the_screen() {
        let (_d, det) = det("Vita3K.exe", &[]);
        let i = intents(&ctx_for(&det, "psvita", 1440, Tier::VeryHigh));
        assert_eq!(value(&i, &["resolution-multiplier"]).as_deref(), Some("3"));
        assert_eq!(value(&i, &["anisotropic-filtering"]).as_deref(), Some("16"));
    }
}
