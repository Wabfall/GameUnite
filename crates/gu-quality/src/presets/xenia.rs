//! Xenia Canary (`xenia-canary.config.toml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor() as i64;
    vec![
        set(
            "main",
            &["GPU", "draw_resolution_scale_x"],
            Value::Int(f),
            format!("définition ×{f}"),
        ),
        set(
            "main",
            &["GPU", "draw_resolution_scale_y"],
            Value::Int(f),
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
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det("xenia_canary.exe", &["portable.txt"]);
        let i = intents(&ctx_for(&det, "xbox360", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["GPU", "draw_resolution_scale_x"]).as_deref(),
            Some("3")
        );
        assert_eq!(
            value(&i, &["GPU", "draw_resolution_scale_y"]).as_deref(),
            Some("3")
        );
    }
}
