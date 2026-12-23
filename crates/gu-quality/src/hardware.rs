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

/// macOS hardware through Metal and AppKit (E3 on macOS).
#[cfg(target_os = "macos")]
pub struct MetalProbe;

#[cfg(target_os = "macos")]
mod macos {
    //! Minimal Objective-C runtime calls; keeps the crate free of an objc dependency.

    use std::ffi::{c_char, c_void, CStr, CString};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct NSPoint {
        pub x: f64,
        pub y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct NSSize {
        pub width: f64,
        pub height: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct NSRect {
        pub origin: NSPoint,
        pub size: NSSize,
    }

    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        pub fn MTLCreateSystemDefaultDevice() -> *mut c_void;
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {
        /// Loads AppKit so `NSScreen` exists outside an application bundle (CLI runs).
        pub fn NSApplicationLoad() -> bool;
    }

    #[link(name = "objc")]
    extern "C" {
        pub fn objc_getClass(name: *const c_char) -> *mut c_void;
        pub fn sel_registerName(name: *const c_char) -> *mut c_void;
        pub fn objc_msgSend();
        #[cfg(target_arch = "x86_64")]
        pub fn objc_msgSend_stret(ret: *mut c_void, obj: *mut c_void, sel: *mut c_void);
    }

    pub fn class(name: &str) -> *mut c_void {
        let name = CString::new(name).expect("class name");
        // SAFETY: a NUL-terminated class name; the runtime returns a class or null.
        unsafe { objc_getClass(name.as_ptr()) }
    }

    fn selector(name: &str) -> *mut c_void {
        let name = CString::new(name).expect("selector name");
        // SAFETY: a NUL-terminated selector name.
        unsafe { sel_registerName(name.as_ptr()) }
    }

    /// `[obj selector]` with the return type of the selector.
    ///
    /// SAFETY: the caller guarantees that the selector returns `R` and that `obj` responds to it.
    pub unsafe fn msg_send<R>(obj: *mut c_void, selector: &str) -> R {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> R =
            std::mem::transmute(objc_msgSend as *const ());
        f(obj, self::selector(selector))
    }

    /// `[obj frame]` (NSRect), which needs the x86_64 struct-return convention.
    ///
    /// SAFETY: `obj` must be an NSScreen (or another object whose `frame` returns an NSRect).
    pub unsafe fn screen_frame(obj: *mut c_void) -> NSRect {
        #[cfg(target_arch = "x86_64")]
        {
            let mut rect = NSRect::default();
            let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
                std::mem::transmute(objc_msgSend_stret as *const ());
            f(
                &mut rect as *mut NSRect as *mut c_void,
                obj,
                self::selector("frame"),
            );
            rect
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            msg_send(obj, "frame")
        }
    }

    /// SAFETY: `ptr` is a valid UTF-8 string returned by `UTF8String`, or null.
    pub unsafe fn utf8(ptr: *const c_char) -> String {
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

#[cfg(target_os = "macos")]
impl HardwareProbe for MetalProbe {
    fn gpu(&self) -> Option<Gpu> {
        use std::ffi::{c_char, c_void};
        // SAFETY: Metal and the Objective-C runtime return valid objects for the duration of
        // the calls; strings are copied before they can go away.
        unsafe {
            let device = macos::MTLCreateSystemDefaultDevice();
            if device.is_null() {
                return None;
            }
            let name: *mut c_void = macos::msg_send(device, "name");
            let name: *const c_char = macos::msg_send(name, "UTF8String");
            let name = macos::utf8(name);
            // Unified memory: Metal reports the working set the GPU may use, not dedicated VRAM.
            let working_set: u64 = macos::msg_send(device, "recommendedMaxWorkingSetSize");
            Some(Gpu {
                name,
                vendor: GpuVendor::Other,
                vram_mb: (working_set / (1024 * 1024)) as u32,
                integrated: true,
            })
        }
    }

    fn display(&self) -> Option<Display> {
        // SAFETY: AppKit's NSScreen and the Objective-C runtime are used with their documented
        // selectors; every null answer is handled.
        unsafe {
            let _ = macos::NSApplicationLoad();
            let screen_class = macos::class("NSScreen");
            if screen_class.is_null() {
                return None;
            }
            let screen: *mut std::ffi::c_void = macos::msg_send(screen_class, "mainScreen");
            if screen.is_null() {
                return None;
            }
            let scale: f64 = macos::msg_send(screen, "backingScaleFactor");
            let frame = macos::screen_frame(screen);
            let max_fps: i64 = macos::msg_send(screen, "maximumFramesPerSecond");
            if !scale.is_finite() || scale <= 0.0 {
                return None;
            }
            let width = (frame.size.width * scale).round().max(0.0) as u32;
            let height = (frame.size.height * scale).round().max(0.0) as u32;
            if width == 0 || height == 0 {
                return None;
            }
            let hz = u32::try_from(max_fps).ok().filter(|h| *h > 0).unwrap_or(60);
            Some(Display { width, height, hz })
        }
    }
}

/// The probe of the running platform. Linux gets its own in L1; until then nothing is
/// reported there, which keeps the quality presets on their defaults.
#[cfg(windows)]
pub use DxgiProbe as Probe;

#[cfg(target_os = "macos")]
pub use MetalProbe as Probe;

#[cfg(target_os = "linux")]
pub use linux::LinuxProbe as Probe;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub struct Probe;

/// Android: only the app's activity knows its screen; it says so at start-up.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
static DISPLAY: std::sync::OnceLock<Display> = std::sync::OnceLock::new();

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn set_display(display: Display) {
    let _ = DISPLAY.set(display);
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
impl HardwareProbe for Probe {
    fn gpu(&self) -> Option<Gpu> {
        None
    }

    fn display(&self) -> Option<Display> {
        DISPLAY.get().cloned()
    }
}

/// Linux: Vulkan's summary or `/sys/class/drm`, and the Deck's 1280x800 screen.
#[cfg(target_os = "linux")]
mod linux {
    use super::*;

    pub struct LinuxProbe;

    /// `GPU0: … vendorID = 0x10de … deviceType = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU
    /// deviceName = NVIDIA GeForce …` of `vulkaninfo --summary`.
    pub fn parse_vulkan_summary(text: &str) -> Option<Gpu> {
        let block = text
            .split("GPU0:")
            .nth(1)?
            .split("GPU1:")
            .next()
            .unwrap_or_default();
        let field = |name: &str| {
            block
                .lines()
                .find_map(|l| l.trim().strip_prefix(name)?.trim().strip_prefix('='))
                .map(str::trim)
        };
        let vendor = field("vendorID")
            .and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok())
            .map(GpuVendor::from_pci)?;
        let name = field("deviceName")?.to_string();
        let integrated = field("deviceType").is_some_and(|t| t.contains("INTEGRATED"))
            || vendor == GpuVendor::Intel;
        Some(Gpu {
            name,
            vendor,
            vram_mb: 0,
            integrated,
        })
    }

    fn sysfs_gpu() -> Option<Gpu> {
        for card in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
            let name = card.file_name().to_string_lossy().into_owned();
            if !name
                .strip_prefix("card")
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
            {
                continue;
            }
            let device = card.path().join("device");
            let read = |f: &str| std::fs::read_to_string(device.join(f)).ok();
            let vendor = read("vendor")
                .and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok())
                .map(GpuVendor::from_pci)?;
            let vram = read("mem_info_vram_total")
                .and_then(|v| v.trim().parse::<u64>().ok())
                .map(|b| (b / (1024 * 1024)) as u32)
                .unwrap_or(0);
            let name = read("uevent")
                .and_then(|u| {
                    u.lines()
                        .find_map(|l| l.strip_prefix("DRIVER=").map(str::to_string))
                })
                .unwrap_or_else(|| format!("{vendor:?}"));
            return Some(Gpu {
                name,
                vendor,
                vram_mb: vram,
                integrated: vram < 512,
            });
        }
        None
    }

    /// `board_vendor` and `product_name` of the DMI: a Steam Deck (Jupiter LCD, Galileo OLED).
    pub fn is_deck_from(board_vendor: &str, product_name: &str) -> bool {
        board_vendor.trim().eq_ignore_ascii_case("Valve")
            && matches!(product_name.trim(), "Jupiter" | "Galileo")
    }

    pub fn is_steam_deck() -> bool {
        let read = |f: &str| {
            std::fs::read_to_string(format!("/sys/devices/virtual/dmi/id/{f}")).unwrap_or_default()
        };
        is_deck_from(&read("board_vendor"), &read("product_name"))
    }

    impl HardwareProbe for LinuxProbe {
        fn gpu(&self) -> Option<Gpu> {
            sysfs_gpu().or_else(|| {
                let out = std::process::Command::new("vulkaninfo")
                    .arg("--summary")
                    .output()
                    .ok()?;
                parse_vulkan_summary(&String::from_utf8_lossy(&out.stdout))
            })
        }

        fn display(&self) -> Option<Display> {
            is_steam_deck().then_some(Display {
                width: 1280,
                height: 800,
                hz: 60,
            })
        }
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

    #[cfg(target_os = "linux")]
    #[test]
    fn vulkan_summary_gives_the_gpu() {
        let text = "Devices:\n========\nGPU0:\n\tapiVersion = 4206819\n\tvendorID = 0x10de\n\tdeviceID = 0x2684\n\tdeviceType = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU\n\tdeviceName = NVIDIA GeForce RTX 4090\n";
        let gpu = linux::parse_vulkan_summary(text).unwrap();
        assert_eq!(gpu.name, "NVIDIA GeForce RTX 4090");
        assert_eq!(gpu.vendor, GpuVendor::Nvidia);
        assert!(!gpu.integrated);
        assert!(linux::parse_vulkan_summary("no devices").is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_steam_deck_is_recognised_by_its_dmi() {
        assert!(linux::is_deck_from("Valve", "Jupiter"));
        assert!(linux::is_deck_from("Valve", "Galileo"));
        assert!(!linux::is_deck_from("Valve", "Other"));
        assert!(!linux::is_deck_from("ASUSTeK", "Jupiter"));
    }
}
