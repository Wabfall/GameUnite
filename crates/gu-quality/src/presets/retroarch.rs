//! RetroArch: video driver and the options of the 3D cores (one global options file).

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

/// Allowed internal-resolution factors, ascending. Beetle PSX HW (`1x, 2x, 4x, 8x, 16x`);
/// ParaLLEl-RDP (`2x, 4x, 8x`); Flycast and PPSSPP (up to 8x, no 7x).
const BEETLE_PSX: &[u32] = &[1, 2, 4, 8, 16];
const PARALLEL_RDP: &[u32] = &[2, 4, 8];
const FLYCAST: &[u32] = &[1, 2, 3, 4, 5, 6, 8];
const PPSSPP: &[u32] = &[1, 2, 3, 4, 5, 6, 8];

/// The largest allowed value not above `want`; the smallest value when `want` is below all.
/// `list` must be sorted ascending.
fn nearest(list: &[u32], want: u32) -> u32 {
    let mut best = list[0];
    for &v in list {
        if v <= want {
            best = v;
        }
    }
    best
}

/// melonDS DS layouts, with each one's bounding box and the area of its screens (DS: two
/// 256x192 screens; "hybrid-top" at ratio 2: the top screen doubled, both small at its side).
const DS_LAYOUTS: &[(&str, (f64, f64), f64)] = &[
    ("top-bottom", (256.0, 384.0), 2.0 * 256.0 * 192.0),
    ("left-right", (512.0, 192.0), 2.0 * 256.0 * 192.0),
    ("hybrid-top", (768.0, 384.0), 6.0 * 256.0 * 192.0),
];

/// DS layouts, the one that covers the most of a `width` x `height` screen first (stacked in
/// portrait or on a dual-screen device, hybrid in 16:9, side by side in 21:9); the others
/// follow, for the core's layout toggle.
pub fn ds_layouts(width: u32, height: u32) -> Vec<&'static str> {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let fill = |&(_, (bw, bh), area): &(&str, (f64, f64), f64)| {
        let s = (w / bw).min(h / bh);
        s * s * area / (w * h)
    };
    let mut l: Vec<_> = DS_LAYOUTS.to_vec();
    l.sort_by(|a, b| fill(b).total_cmp(&fill(a)));
    l.into_iter().map(|(n, ..)| n).collect()
}

pub fn intents(ctx: &QualityCtx) -> Vec<Intent> {
    let f = ctx.factor();
    let mut out = vec![
        set(
            "main",
            &["video_driver"],
            Value::str(if ctx.vulkan() { "vulkan" } else { "d3d12" }),
            "pilote graphique",
        ),
        set(
            "main",
            &["global_core_options"],
            Value::str("true"),
            "options des cœurs dans un seul fichier",
        ),
        set(
            "main",
            &["video_vsync"],
            Value::str("true"),
            "synchronisation verticale",
        ),
    ];
    let opt = |k: &str, v: String| {
        set(
            "core-options",
            &[k],
            Value::Str(v),
            format!("définition ×{f}"),
        )
    };
    match ctx.system {
        "psx" => out.push(opt(
            "beetle_psx_hw_internal_resolution",
            format!("{}x", nearest(BEETLE_PSX, f)),
        )),
        "n64" => {
            out.push(opt("mupen64plus-rdp-plugin", "parallel".into()));
            out.push(opt(
                "mupen64plus-parallel-rdp-upscaling",
                format!("{}x", nearest(PARALLEL_RDP, f)),
            ));
        }
        "dreamcast" | "naomi" | "atomiswave" => {
            let n = nearest(FLYCAST, f);
            out.push(opt(
                "reicast_internal_resolution",
                format!("{}x{}", 640 * n, 480 * n),
            ));
        }
        "psp" => {
            let n = nearest(PPSSPP, f);
            out.push(opt(
                "ppsspp_internal_resolution",
                format!("{}x{}", 480 * n, 272 * n),
            ));
        }
        "nds" => {
            let layouts = ds_layouts(ctx.display.width, ctx.display.height);
            out.push(set(
                "core-options",
                &["melonds_number_of_screen_layouts"],
                Value::Str(layouts.len().to_string()),
                "dispositions des deux écrans",
            ));
            for (i, l) in layouts.iter().enumerate() {
                out.push(set(
                    "core-options",
                    &[format!("melonds_screen_layout{}", i + 1).as_str()],
                    Value::str(*l),
                    if i == 0 {
                        "la disposition qui remplit le mieux cet écran".to_string()
                    } else {
                        "autre disposition (bascule en jeu)".to_string()
                    },
                ));
            }
            out.push(set(
                "core-options",
                &["melonds_hybrid_ratio"],
                Value::str("2"),
                "hybride : écran du haut doublé",
            ));
            out.push(set(
                "core-options",
                &["melonds_hybrid_small_screen"],
                Value::str("both"),
                "hybride : les deux petits écrans",
            ));
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {

    #[test]
    fn ds_layout_fills_the_screen_best() {
        assert_eq!(ds_layouts(3440, 1440)[0], "left-right", "21:9");
        assert_eq!(ds_layouts(1920, 1080)[0], "hybrid-top", "16:9");
        assert_eq!(ds_layouts(1080, 2340)[0], "top-bottom", "portrait");
        assert_eq!(ds_layouts(1920, 1080).len(), 3);
    }
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn psx_gets_vulkan_and_the_core_option() {
        let (_d, det) = det("retroarch.exe", &[]);
        let i = intents(&ctx_for(&det, "psx", 1440, Tier::VeryHigh));
        assert_eq!(value(&i, &["video_driver"]).as_deref(), Some("vulkan"));
        assert_eq!(value(&i, &["global_core_options"]).as_deref(), Some("true"));
        assert_eq!(
            value(&i, &["beetle_psx_hw_internal_resolution"]).as_deref(),
            Some("8x")
        );
        assert!(i
            .iter()
            .any(|x| x.role == "core-options" && x.key.0 == ["beetle_psx_hw_internal_resolution"]));
    }

    #[test]
    fn n64_uses_parallel_rdp() {
        let (_d, det) = det("retroarch.exe", &[]);
        let i = intents(&ctx_for(&det, "n64", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&i, &["mupen64plus-rdp-plugin"]).as_deref(),
            Some("parallel")
        );
        assert_eq!(
            value(&i, &["mupen64plus-parallel-rdp-upscaling"]).as_deref(),
            Some("8x")
        );
    }

    #[test]
    fn dreamcast_and_psp_get_their_resolution_strings() {
        let (_d, det) = det("retroarch.exe", &[]);
        let d = intents(&ctx_for(&det, "dreamcast", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&d, &["reicast_internal_resolution"]).as_deref(),
            Some("3840x2880")
        );
        let p = intents(&ctx_for(&det, "psp", 1440, Tier::VeryHigh));
        assert_eq!(
            value(&p, &["ppsspp_internal_resolution"]).as_deref(),
            Some("3840x2176")
        );
    }

    #[test]
    fn a_2d_system_has_no_core_options() {
        let (_d, det) = det("retroarch.exe", &[]);
        let i = intents(&ctx_for(&det, "snes", 1440, Tier::VeryHigh));
        assert!(i.iter().all(|x| x.role != "core-options"));
    }

    #[test]
    fn nearest_rounds_down_to_an_allowed_value() {
        assert_eq!(nearest(&[1, 2, 4, 8, 16], 6), 4);
        assert_eq!(nearest(&[1, 2, 4, 8, 16], 100), 16);
        assert_eq!(nearest(&[2, 4, 8], 1), 2);
    }
}
