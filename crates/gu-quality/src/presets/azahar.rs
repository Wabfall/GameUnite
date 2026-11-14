//! Azahar (`qt-config.ini`): top screen at 1:1 of the target (ref-configs `ECHELLES`).

use super::{set, QualityCtx};
use crate::tier::Tier;
use gu_emu::{Intent, Value};

/// Azahar's `layout_option` values, with each layout's bounding box and the area of its
/// screens (3DS: top 400x240, bottom 320x240; "large screen" at its default 4:1 proportion).
const LAYOUTS: &[(i64, &str, (f64, f64), f64)] = &[
    (
        0,
        "écrans l'un sur l'autre",
        (400.0, 480.0),
        400.0 * 240.0 + 320.0 * 240.0,
    ),
    (
        2,
        "grand écran",
        (480.0, 240.0),
        400.0 * 240.0 + 80.0 * 60.0,
    ),
    (
        3,
        "écrans côte à côte",
        (720.0, 240.0),
        400.0 * 240.0 + 320.0 * 240.0,
    ),
];

/// The layout whose screens cover the most of a `width` x `height` display: stacked on a
/// portrait (or dual-screen) device, large screen in 16:9, side by side in 21:9.
pub fn best_layout(width: u32, height: u32) -> (i64, &'static str) {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let fill = |&(_, _, (bw, bh), area): &(i64, &str, (f64, f64), f64)| {
        let s = (w / bw).min(h / bh);
        s * s * area / (w * h)
    };
    LAYOUTS
        .iter()
        .max_by(|a, b| fill(a).total_cmp(&fill(b)))
        .map_or((0, ""), |&(v, l, ..)| (v, l))
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let (layout, layout_label) = best_layout(ctx.display.width, ctx.display.height);
    let f = crate::scale::factor(
        "n3ds",
        ctx.display.height,
        Tier::Medium,
        crate::scale::cap("azahar", ctx.tier),
    );
    vec![
        set(
            "main",
            &["Renderer", "resolution_factor"],
            Value::Int(f as i64),
            format!("écran du haut à 1 pour 1 (×{f})"),
        ),
        set(
            "main",
            &["Renderer", "resolution_factor\\default"],
            Value::str("false"),
            "valeur prise en compte",
        ),
        set(
            "main",
            &["Layout", "layout_option"],
            Value::Int(layout),
            format!("{layout_label} (remplit le mieux cet écran)"),
        ),
        set(
            "main",
            &["Layout", "layout_option\\default"],
            Value::str("false"),
            "valeur prise en compte",
        ),
        set(
            "main",
            &["Renderer", "graphics_api"],
            Value::Int(2),
            "Vulkan",
        ),
        set(
            "main",
            &["Renderer", "graphics_api\\default"],
            Value::str("false"),
            "valeur prise en compte",
        ),
    ]
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_layout_fills_the_screen_best() {
        assert_eq!(best_layout(3440, 1440).0, 3, "21:9: side by side");
        assert_eq!(best_layout(1920, 1080).0, 2, "16:9: large screen");
        assert_eq!(best_layout(1080, 2340).0, 0, "portrait: stacked");
    }
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn very_high_at_1440_is_save_nas() {
        let (_d, det) = det_dir("azahar.exe", &["user"]);
        let i = intents(&ctx_for(&det, "n3ds", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["Renderer", "resolution_factor"]).as_deref(),
            Some("6")
        );
        assert_eq!(
            value(&i, &["Renderer", "resolution_factor\\default"]).as_deref(),
            Some("false")
        );
        assert_eq!(
            value(&i, &["Renderer", "graphics_api"]).as_deref(),
            Some("2")
        );
        assert_eq!(
            value(&i, &["Renderer", "graphics_api\\default"]).as_deref(),
            Some("false")
        );
    }
}
