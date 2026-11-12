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

impl Tier {
    /// Spec emulation §7.2. Unknown GPU: Medium.
    pub fn of(gpu: Option<&Gpu>) -> Self {
        match gpu {
            None => Tier::Medium,
            Some(g) if g.integrated || g.vram_mb < 3 * 1024 => Tier::Light,
            Some(g) if g.vram_mb < 6 * 1024 => Tier::Medium,
            Some(g) if g.vram_mb < 11 * 1024 => Tier::High,
            Some(_) => Tier::VeryHigh,
        }
    }

    const ALL: [Tier; 4] = [Tier::Light, Tier::Medium, Tier::High, Tier::VeryHigh];

    pub fn biased(self, bias: i8) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap() as i32 + bias as i32;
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
