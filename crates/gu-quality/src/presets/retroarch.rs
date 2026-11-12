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
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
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
