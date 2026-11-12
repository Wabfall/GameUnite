//! xemu (`xemu.toml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![set(
        "main",
        &["display", "quality", "surface_scale"],
        Value::Int(f as i64),
        format!("définition ×{f}"),
    )]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det("xemu.exe", &["xemu.toml"]);
        let i = intents(&ctx_for(&det, "xbox", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["display", "quality", "surface_scale"]).as_deref(),
            Some("3")
        );
    }
}
