//! RPCS3 (`config/config.yml`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set(
            "main",
            &["Video", "Resolution Scale"],
            Value::Int(f as i64 * 100),
            format!("définition {} %", f * 100),
        ),
        set(
            "main",
            &["Video", "Anisotropic Filter Override"],
            Value::Int(if ctx.light() { 0 } else { 16 }),
            "filtrage anisotrope",
        ),
        set(
            "main",
            &["Video", "Shader Mode"],
            Value::str("Async with Shader Interpreter"),
            "moins de saccades au premier passage",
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
        let (_d, det) = det("rpcs3.exe", &[]);
        let i = intents(&ctx_for(&det, "ps3", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Video", "Resolution Scale"]).as_deref(),
            Some("300")
        );
        assert_eq!(
            value(&i, &["Video", "Anisotropic Filter Override"]).as_deref(),
            Some("16")
        );
        assert_eq!(
            value(&i, &["Video", "Shader Mode"]).as_deref(),
            Some("Async with Shader Interpreter")
        );
    }
}
