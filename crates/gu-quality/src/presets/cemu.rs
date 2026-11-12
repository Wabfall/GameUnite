//! Cemu (`settings.xml`): resolution comes from graphic packs (out of scope); Vulkan and
//! asynchronous shader compilation.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(_ctx: &QualityCtx) -> Vec<Intent> {
    vec![
        set(
            "main",
            &["content", "Graphic", "api"],
            Value::Int(1),
            "Vulkan",
        ),
        set(
            "main",
            &["content", "Graphic", "AsyncCompile"],
            Value::str("true"),
            "compilation des shaders asynchrone",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn vulkan_and_async_compile() {
        let (_d, det) = det("cemu.exe", &["settings.xml"]);
        let i = intents(&ctx_for(&det, "wiiu", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["content", "Graphic", "api"]).as_deref(),
            Some("1")
        );
        assert_eq!(
            value(&i, &["content", "Graphic", "AsyncCompile"]).as_deref(),
            Some("true")
        );
    }
}
