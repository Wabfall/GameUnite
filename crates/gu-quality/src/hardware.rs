use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

impl GpuVendor {
    pub fn from_pci(id: u32) -> Self {
        match id {
            0x10de => GpuVendor::Nvidia,
            0x1002 | 0x1022 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            _ => GpuVendor::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Gpu {
    pub name: String,
    pub vendor: GpuVendor,
    /// Dedicated video memory, MiB (0 for most integrated GPUs).
    pub vram_mb: u32,
    /// No dedicated memory, or an Intel/AMD APU.
    pub integrated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Display {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
}

pub trait HardwareProbe: Send + Sync {
    fn gpu(&self) -> Option<Gpu>;
    fn display(&self) -> Option<Display>;
}

#[cfg(windows)]
pub struct DxgiProbe;

#[cfg(windows)]
impl HardwareProbe for DxgiProbe {
    fn gpu(&self) -> Option<Gpu> {
        use windows::Win32::Graphics::Dxgi::*;
        // SAFETY: plain DXGI calls; the adapter description is a fixed-size struct.
        unsafe {
            let f: IDXGIFactory6 = CreateDXGIFactory1().ok()?;
            let a: IDXGIAdapter1 = f
                .EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
                .ok()?;
            let d = a.GetDesc1().ok()?;
            if d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                return None;
            }
            let end = d
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(d.Description.len());
            let vram_mb = (d.DedicatedVideoMemory / (1024 * 1024)) as u32;
            let vendor = GpuVendor::from_pci(d.VendorId);
            Some(Gpu {
                name: String::from_utf16_lossy(&d.Description[..end]),
                vendor,
                vram_mb,
                integrated: vram_mb < 512 || vendor == GpuVendor::Intel && vram_mb < 4096,
            })
        }
    }

    fn display(&self) -> Option<Display> {
        use windows::Win32::Graphics::Gdi::*;
        // SAFETY: EnumDisplaySettingsW fills a DEVMODEW whose size is set first.
        unsafe {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut dm)
                .as_bool()
                .then_some(Display {
                    width: dm.dmPelsWidth,
                    height: dm.dmPelsHeight,
                    hz: dm.dmDisplayFrequency,
                })
        }
    }
}

/// The probe of the running platform. macOS and Linux get theirs in M1 and L1; until then
/// nothing is reported, which keeps the quality presets on their defaults.
#[cfg(windows)]
pub use DxgiProbe as Probe;

#[cfg(not(windows))]
pub struct Probe;

#[cfg(not(windows))]
impl HardwareProbe for Probe {
    fn gpu(&self) -> Option<Gpu> {
        None
    }

    fn display(&self) -> Option<Display> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_by_pci_id() {
        assert_eq!(GpuVendor::from_pci(0x10de), GpuVendor::Nvidia);
        assert_eq!(GpuVendor::from_pci(0x1002), GpuVendor::Amd);
        assert_eq!(GpuVendor::from_pci(0x8086), GpuVendor::Intel);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "prints the real hardware"]
    fn real_probe() {
        println!("{:?} {:?}", DxgiProbe.gpu(), DxgiProbe.display());
    }
}
