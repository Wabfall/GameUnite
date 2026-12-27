use crate::hardware::Gpu;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Tier {
    Light,
    Medium,
    High,
    VeryHigh,
}

/// E3 level of an Apple Silicon GPU from Metal's device name (`Apple M1`, `Apple M3 Max`…).
///
/// Unified memory makes the Windows VRAM thresholds meaningless, so the family decides:
/// base chips (M1–M4) are Medium, Pro are High, Max and Ultra are Very High. Intel Macs and
/// unknown names fall through to the VRAM rules.
pub fn apple_tier(name: &str) -> Option<Tier> {
    let name = name.trim().to_ascii_lowercase();
    let rest = name.strip_prefix("apple ")?;
    let mut parts = rest.split_whitespace();
    let chip = parts.next()?;
    if !matches!(chip, "m1" | "m2" | "m3" | "m4" | "m5") {
        return None;
    }
    let suffix = parts.collect::<Vec<_>>().join(" ");
    if suffix.contains("max") || suffix.contains("ultra") {
        Some(Tier::VeryHigh)
    } else if suffix.contains("pro") {
        Some(Tier::High)
    } else {
        Some(Tier::Medium)
    }
}

impl Tier {
    /// Spec emulation §7.2. Unknown GPU: Medium.
    pub fn of(gpu: Option<&Gpu>) -> Self {
        let Some(g) = gpu else {
            return Tier::Medium;
        };
        if let Some(tier) = apple_tier(&g.name) {
            return tier;
        }
        if g.integrated || g.vram_mb < 3 * 1024 {
            Tier::Light
        } else if g.vram_mb < 6 * 1024 {
            Tier::Medium
        } else if g.vram_mb < 11 * 1024 {
            Tier::High
        } else {
            Tier::VeryHigh
        }
    }

    const ALL: [Tier; 4] = [Tier::Light, Tier::Medium, Tier::High, Tier::VeryHigh];

    pub fn biased(self, bias: i8) -> Self {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        let i = at as i32 + bias as i32;
        Self::ALL[i.clamp(0, 3) as usize]
    }

    pub fn supersampling(self) -> f32 {
        match self {
            Tier::Light | Tier::Medium => 1.0,
            Tier::High => 1.5,
            Tier::VeryHigh => 2.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::GpuVendor;

    fn gpu(vram_mb: u32, integrated: bool) -> Gpu {
        Gpu {
            name: "x".into(),
            vendor: GpuVendor::Nvidia,
            vram_mb,
            integrated,
        }
    }

    #[test]
    fn apple_silicon_families_map_to_e3_levels() {
        let table = [
            ("Apple M1", Tier::Medium),
            ("Apple M1 Pro", Tier::High),
            ("Apple M1 Max", Tier::VeryHigh),
            ("Apple M1 Ultra", Tier::VeryHigh),
            ("Apple M2", Tier::Medium),
            ("Apple M2 Pro", Tier::High),
            ("Apple M2 Max", Tier::VeryHigh),
            ("Apple M2 Ultra", Tier::VeryHigh),
            ("Apple M3", Tier::Medium),
            ("Apple M3 Pro", Tier::High),
            ("Apple M3 Max", Tier::VeryHigh),
            ("Apple M4", Tier::Medium),
            ("Apple M4 Pro", Tier::High),
            ("Apple M4 Max", Tier::VeryHigh),
        ];
        for (name, want) in table {
            assert_eq!(apple_tier(name), Some(want), "{name}");
        }
        assert_eq!(
            apple_tier("Apple M1 Max (10-core GPU)"),
            Some(Tier::VeryHigh)
        );
        assert_eq!(apple_tier("Intel(R) Iris(TM) Plus Graphics"), None);
        assert_eq!(apple_tier("Apple A17 Pro"), None);
    }

    #[test]
    fn apple_gpus_ignore_the_unified_memory_size() {
        let g = Gpu {
            name: "Apple M1".into(),
            vendor: GpuVendor::Other,
            vram_mb: 0,
            integrated: true,
        };
        assert_eq!(
            Tier::of(Some(&g)),
            Tier::Medium,
            "not Light like an Intel iGPU"
        );
    }

    #[test]
    fn tiers_from_video_memory() {
        assert_eq!(Tier::of(Some(&gpu(0, true))), Tier::Light);
        assert_eq!(Tier::of(Some(&gpu(2048, false))), Tier::Light);
        assert_eq!(Tier::of(Some(&gpu(4096, false))), Tier::Medium);
        assert_eq!(Tier::of(Some(&gpu(8192, false))), Tier::High);
        assert_eq!(Tier::of(Some(&gpu(12227, false))), Tier::VeryHigh);
        assert_eq!(Tier::of(None), Tier::Medium);
    }

    #[test]
    fn bias_moves_one_step_and_stays_in_range() {
        assert_eq!(Tier::High.biased(1), Tier::VeryHigh);
        assert_eq!(Tier::VeryHigh.biased(1), Tier::VeryHigh);
        assert_eq!(Tier::Light.biased(-1), Tier::Light);
        assert_eq!(Tier::Medium.biased(-1), Tier::Light);
    }

    #[test]
    fn supersampling_per_tier() {
        assert_eq!(Tier::VeryHigh.supersampling(), 2.0);
        assert_eq!(Tier::High.supersampling(), 1.5);
        assert_eq!(Tier::Medium.supersampling(), 1.0);
    }
}
