//! Internal resolution factor (spec emulation §7.3).

use crate::tier::Tier;

/// Native height of the 3D systems GameUnite scales (ES-DE ids). 2D systems: none.
pub fn native_height(system: &str) -> Option<u32> {
    Some(match system {
        "psx" | "n64" | "n3ds" => 240,
        "nds" => 192,
        "psp" => 272,
        "ps2" => 448,
        "gc" | "wii" => 528,
        "dreamcast" | "naomi" | "atomiswave" | "xbox" => 480,
        "psvita" => 544,
        "wiiu" | "ps3" | "xbox360" | "switch" => 720,
        _ => return None,
    })
}

/// Highest factor per emulator and tier. Very high values follow Wabfall's verified settings
/// (PCSX2 6x, Dolphin 5x, Eden 3x, Azahar up to 9x).
pub fn cap(emulator: &str, tier: Tier) -> u32 {
    let row: [u32; 4] = match emulator {
        "pcsx2" | "duckstation" | "ppsspp" => [2, 4, 5, 6],
        "dolphin" | "flycast" => [2, 3, 4, 5],
        "melonds" => [2, 4, 6, 8],
        "azahar" => [3, 5, 7, 9],
        "eden" | "ryujinx" => [1, 1, 2, 3],
        "rpcs3" | "vita3k" | "xemu" | "xenia" => [1, 1, 2, 3],
        "retroarch" => [2, 4, 6, 8],
        _ => [1, 1, 1, 1],
    };
    row[tier as usize]
}

/// `ceil(height × supersampling(tier) / native)`, at least 1, at most `cap`.
pub fn factor(system: &str, height: u32, tier: Tier, cap: u32) -> u32 {
    let Some(native) = native_height(system) else {
        return 1;
    };
    let want = (height as f32 * tier.supersampling() / native as f32).ceil() as u32;
    want.clamp(1, cap.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_examples() {
        // 1440 lines, Very high, PS2: 1440 × 2 / 448 = 6.4 → 7, capped at 6.
        assert_eq!(
            factor("ps2", 1440, Tier::VeryHigh, cap("pcsx2", Tier::VeryHigh)),
            6
        );
        // 1080p stream, High, PS2: 1080 × 1.5 / 448 = 3.6 → 4.
        assert_eq!(factor("ps2", 1080, Tier::High, cap("pcsx2", Tier::High)), 4);
    }

    #[test]
    fn matches_the_verified_save_nas_values() {
        // pc/emulateurs/pcsx2.ini: 6x at 1440 lines; mode-jeu.py: 4x at ≤ 1200 lines.
        assert_eq!(
            factor("ps2", 1440, Tier::VeryHigh, cap("pcsx2", Tier::VeryHigh)),
            6
        );
        assert_eq!(
            factor("ps2", 1080, Tier::VeryHigh, cap("pcsx2", Tier::VeryHigh)),
            5
        );
        // Azahar, top screen 1:1 (ceil(h / 240), 5 to 9 in mode-jeu.py): 1440 → 6, 1080 → 5.
        assert_eq!(
            factor("n3ds", 1440, Tier::Medium, cap("azahar", Tier::VeryHigh)),
            6
        );
        // Dolphin 5x at 1440 lines (GFX.ini of ref-configs): 1440 × 2 / 528 = 5.45 → 6, cap 6; see
        // decisions: the cap for Very high is 5 to match the verified value.
        assert_eq!(
            factor("gc", 1440, Tier::VeryHigh, cap("dolphin", Tier::VeryHigh)),
            5
        );
    }

    #[test]
    fn never_below_one_and_unknown_systems_are_one() {
        assert_eq!(factor("ps2", 240, Tier::Light, 8), 1);
        assert_eq!(factor("nes", 1440, Tier::VeryHigh, 8), 1);
    }
}
