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

#[cfg(not(any(windows, target_os = "macos")))]
pub struct Probe;

#[cfg(not(any(windows, target_os = "macos")))]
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
