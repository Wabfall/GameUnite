//! DuckStation (`settings.ini`).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    vec![
        set(
            "main",
            &["GPU", "ResolutionScale"],
            Value::Int(f as i64),
            format!("définition ×{f}"),
        ),
        set(
            "main",
            &["GPU", "Renderer"],
            Value::str(ctx.native_backend()),
            "pilote graphique",
        ),
        set(
            "main",
            &["GPU", "PGXPEnable"],
            Value::Bool(!ctx.light()),
            "géométrie précise",
        ),
        set(
            "main",
            &["GPU", "TrueColor"],
            Value::Bool(true),
            "couleurs 24 bits",
        ),
        set(
            "main",
            &["Display", "VSync"],
            Value::Bool(true),
            "synchronisation verticale",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::hardware::{Display, GpuVendor};
    use crate::tier::Tier;

    #[test]
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det("duckstation-qt.exe", &["portable.txt"]);
        let i = intents(&ctx_for(&det, "psx", 1440, Tier::VeryHigh));
        assert_eq!(value(&i, &["GPU", "ResolutionScale"]).as_deref(), Some("6"));
        assert_eq!(
            value(&i, &["GPU", "Renderer"]).as_deref(),
            Some(backend("Vulkan"))
        );
        assert_eq!(value(&i, &["GPU", "PGXPEnable"]).as_deref(), Some("true"));
        assert_eq!(value(&i, &["GPU", "TrueColor"]).as_deref(), Some("true"));
        assert_eq!(value(&i, &["Display", "VSync"]).as_deref(), Some("true"));
    }

    #[test]
    fn light_and_intel_keep_it_cheap() {
        let (_d, det) = det("duckstation-qt.exe", &["portable.txt"]);
        let ctx = QualityCtx {
            det: &det,
            system: "psx",
            display: Display {
                width: 1920,
                height: 1080,
                hz: 144,
            },
            tier: Tier::Light,
            vendor: GpuVendor::Intel,
            widescreen: true,
        };
        let i = intents(&ctx);
        assert_eq!(
            value(&i, &["GPU", "Renderer"]).as_deref(),
            Some(backend("D3D12"))
        );
        assert_eq!(value(&i, &["GPU", "ResolutionScale"]).as_deref(), Some("2"));
        assert_eq!(value(&i, &["GPU", "PGXPEnable"]).as_deref(), Some("false"));
    }
}
