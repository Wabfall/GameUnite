//! Pads as SDL 3 sees them, `SDL3.dll` (Windows) or `SDL3.dylib` (macOS) loaded at run time.
//! Two passes, RawInput allowed then not, give the GUID each emulator expects (spec emulation
//! §6.1).

use crate::model::{Pad, PadType};
use std::ffi::{c_char, c_int, CStr};
use std::path::PathBuf;

/// SDL's shared library name on this platform.
#[cfg(target_os = "macos")]
pub const SDL_LIBRARY: &str = "SDL3.dylib";
#[cfg(target_os = "linux")]
pub const SDL_LIBRARY: &str = "libSDL3.so.0";
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub const SDL_LIBRARY: &str = "SDL3.dll";

/// Environment variable that overrides the library path.
#[cfg(target_os = "macos")]
pub const SDL_ENV: &str = "GU_SDL3_DYLIB";
#[cfg(not(target_os = "macos"))]
pub const SDL_ENV: &str = "GU_SDL3_DLL";

pub trait PadSource: Send + Sync {
    fn pads(&self) -> Vec<Pad>;
}

/// One pad of one pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub name: String,
    pub guid: String,
    pub vendor: u16,
    pub product: u16,
    pub sdl_type: i32,
    pub sensors: bool,
    pub player_index: i32,
    pub mapping: String,
}

/// Pads of the XInput pass (RawInput off) in their order, with the GUID of the same pad in the
/// RawInput pass (n-th pad of the same vendor and product).
pub fn merge(raw: &[Seen], xinput: &[Seen]) -> Vec<Pad> {
    merge_on(raw, xinput, cfg!(windows))
}

/// `merge` for a host with XInput (Windows) or without: elsewhere SDL may still give an Xbox pad
/// a player index (HIDAPI), but no emulator has an XInput device to bind it to.
pub fn merge_on(raw: &[Seen], xinput: &[Seen], has_xinput: bool) -> Vec<Pad> {
    let mut used = vec![false; raw.len()];
    xinput
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let r = raw
                .iter()
                .enumerate()
                .find(|(j, r)| !used[*j] && r.vendor == x.vendor && r.product == x.product)
                .map(|(j, r)| {
                    used[j] = true;
                    r
                })
                .unwrap_or(x);
            let kind = PadType::from_vendor(x.vendor, x.sdl_type);
            Pad {
                name: x.name.clone(),
                guid_raw: r.guid.clone(),
                guid_xinput: x.guid.clone(),
                vendor: x.vendor,
                product: x.product,
                kind,
                sensors: x.sensors,
                index: i as u32,
                xinput_slot: (has_xinput && kind == PadType::Xbox && x.player_index >= 0)
                    .then_some(x.player_index as u32),
                apple: false,
                mapping: r.mapping.clone(),
            }
        })
        .collect()
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlGuid {
    #[allow(dead_code)]
    data: [u8; 16],
}

type JoyId = u32;

/// The real source: loads the platform's SDL library each time (a few ms; never during a game).
pub struct Sdl3 {
    pub lib: PathBuf,
}

impl Sdl3 {
    pub fn locate() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let mut candidates = Vec::new();
        if let Some(dir) = &exe_dir {
            candidates.push(dir.join(SDL_LIBRARY));
            // Tauri's `resources/<file>: "./"` mapping keeps the `resources` folder.
            candidates.push(dir.join("resources").join(SDL_LIBRARY));
            // In a macOS bundle, resources live under Contents/Resources.
            #[cfg(target_os = "macos")]
            if let Some(contents) = dir.parent() {
                candidates.push(
                    contents
                        .join("Resources")
                        .join("resources")
                        .join(SDL_LIBRARY),
                );
                candidates.push(contents.join("Resources").join(SDL_LIBRARY));
            }
        }
        let found = candidates.into_iter().find(|p| p.is_file());
        let env = std::env::var_os(SDL_ENV).map(PathBuf::from);
        Self {
            lib: found.or(env).unwrap_or_else(|| PathBuf::from(SDL_LIBRARY)),
        }
    }

    /// One pass. `None` if SDL cannot start.
    fn pass(&self, rawinput: bool) -> Option<Vec<Seen>> {
        // SAFETY: the symbols are SDL 3's public C API, called with their documented types.
        unsafe {
            let lib = libloading::Library::new(&self.lib).ok()?;
            let set_hint: libloading::Symbol<
                unsafe extern "C" fn(*const c_char, *const c_char) -> bool,
            > = lib.get(b"SDL_SetHint\0").ok()?;
            let init: libloading::Symbol<unsafe extern "C" fn(u32) -> bool> =
                lib.get(b"SDL_Init\0").ok()?;
            let quit: libloading::Symbol<unsafe extern "C" fn()> = lib.get(b"SDL_Quit\0").ok()?;
            let pump: libloading::Symbol<unsafe extern "C" fn()> =
                lib.get(b"SDL_PumpEvents\0").ok()?;
            let get_gamepads: libloading::Symbol<unsafe extern "C" fn(*mut c_int) -> *mut JoyId> =
                lib.get(b"SDL_GetGamepads\0").ok()?;
            let free: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void)> =
                lib.get(b"SDL_free\0").ok()?;
            let name_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> *const c_char> =
                lib.get(b"SDL_GetGamepadNameForID\0").ok()?;
            let guid_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> SdlGuid> =
                lib.get(b"SDL_GetGamepadGUIDForID\0").ok()?;
            let guid_str: libloading::Symbol<unsafe extern "C" fn(SdlGuid, *mut c_char, c_int)> =
                lib.get(b"SDL_GUIDToString\0").ok()?;
            let vendor_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> u16> =
                lib.get(b"SDL_GetGamepadVendorForID\0").ok()?;
            let product_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> u16> =
                lib.get(b"SDL_GetGamepadProductForID\0").ok()?;
            let type_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> c_int> =
                lib.get(b"SDL_GetGamepadTypeForID\0").ok()?;
            let player_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> c_int> =
                lib.get(b"SDL_GetGamepadPlayerIndexForID\0").ok()?;
            let mapping_for: libloading::Symbol<unsafe extern "C" fn(JoyId) -> *mut c_char> =
                lib.get(b"SDL_GetGamepadMappingForID\0").ok()?;
            let open: libloading::Symbol<unsafe extern "C" fn(JoyId) -> *mut std::ffi::c_void> =
                lib.get(b"SDL_OpenGamepad\0").ok()?;
            let close: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void)> =
                lib.get(b"SDL_CloseGamepad\0").ok()?;
            let has_sensor: libloading::Symbol<
                unsafe extern "C" fn(*mut std::ffi::c_void, c_int) -> bool,
            > = lib.get(b"SDL_GamepadHasSensor\0").ok()?;

            let hint = |k: &CStr, v: &CStr| set_hint(k.as_ptr(), v.as_ptr());
            hint(c"SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", c"1");
            hint(c"SDL_JOYSTICK_RAWINPUT", if rawinput { c"1" } else { c"0" });
            const SDL_INIT_GAMEPAD: u32 = 0x2000;
            if !init(SDL_INIT_GAMEPAD) {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
            pump();
            let mut n: c_int = 0;
            let ids = get_gamepads(&mut n);
            let mut out = Vec::new();
            for i in 0..n.max(0) as usize {
                let id = *ids.add(i);
                let mut buf = [0 as c_char; 33];
                guid_str(guid_for(id), buf.as_mut_ptr(), 33);
                let gp = open(id);
                // SDL_SENSOR_ACCEL = 1, SDL_SENSOR_GYRO = 2
                let sensors = !gp.is_null() && has_sensor(gp, 1) && has_sensor(gp, 2);
                if !gp.is_null() {
                    close(gp);
                }
                let name = name_for(id);
                let mapping = mapping_for(id);
                out.push(Seen {
                    name: if name.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(name).to_string_lossy().into_owned()
                    },
                    guid: CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned(),
                    vendor: vendor_for(id),
                    product: product_for(id),
                    sdl_type: type_for(id),
                    sensors,
                    player_index: player_for(id),
                    mapping: if mapping.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(mapping).to_string_lossy().into_owned()
                    },
                });
                if !mapping.is_null() {
                    free(mapping.cast());
                }
            }
            if !ids.is_null() {
                free(ids.cast());
            }
            quit();
            Some(out)
        }
    }
}

impl PadSource for Sdl3 {
    fn pads(&self) -> Vec<Pad> {
        // The RawInput hint only exists on Windows: elsewhere both passes would be the same.
        if !cfg!(windows) {
            let Some(seen) = self.pass(true) else {
                return Vec::new();
            };
            return merge(&seen, &seen);
        }
        let (Some(raw), Some(xin)) = (self.pass(true), self.pass(false)) else {
            return Vec::new();
        };
        merge(&raw, &xin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    #[test]
    fn windows_keeps_loading_sdl3_dll() {
        assert_eq!(SDL_LIBRARY, "SDL3.dll");
        assert_eq!(SDL_ENV, "GU_SDL3_DLL");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_loads_the_system_sdl3() {
        assert_eq!(SDL_LIBRARY, "libSDL3.so.0");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_loads_sdl3_dylib() {
        assert_eq!(SDL_LIBRARY, "SDL3.dylib");
        assert_eq!(SDL_ENV, "GU_SDL3_DYLIB");
    }

    fn seen(name: &str, guid: &str, vendor: u16, product: u16) -> Seen {
        Seen {
            name: name.into(),
            guid: guid.into(),
            vendor,
            product,
            sdl_type: 0,
            sensors: false,
            player_index: -1,
            mapping: String::new(),
        }
    }

    #[test]
    fn passes_are_matched_by_vendor_product_and_order() {
        let raw = vec![
            seen("Xbox 360 Controller", "raw-x1", 0x045e, 0x028e),
            seen("PS4 Controller", "raw-p", 0x054c, 0x09cc),
            seen("Xbox 360 Controller", "raw-x2", 0x045e, 0x028e),
        ];
        let xin = vec![
            Seen {
                player_index: 0,
                ..seen("Xbox 360 Controller", "xin-x1", 0x045e, 0x028e)
            },
            seen("PS4 Controller", "xin-p", 0x054c, 0x09cc),
            Seen {
                player_index: 1,
                ..seen("Xbox 360 Controller", "xin-x2", 0x045e, 0x028e)
            },
        ];
        let pads = merge_on(&raw, &xin, true);
        assert_eq!(pads.len(), 3);
        assert_eq!(
            (
                pads[0].guid_raw.as_str(),
                pads[0].guid_xinput.as_str(),
                pads[0].index
            ),
            ("raw-x1", "xin-x1", 0)
        );
        assert_eq!(pads[0].xinput_slot, Some(0));
        assert_eq!(pads[2].guid_xinput, "xin-x2");
        assert_eq!(pads[2].xinput_slot, Some(1));
        assert_eq!(pads[1].kind, PadType::Ps4);
        assert_eq!(pads[1].xinput_slot, None);
    }

    #[test]
    fn no_xinput_slot_without_xinput() {
        let x = Seen {
            player_index: 0,
            ..seen("Xbox Wireless Controller", "g", 0x045e, 0x0b13)
        };
        let one = std::slice::from_ref(&x);
        let pads = merge_on(one, one, false);
        assert_eq!(pads[0].kind, PadType::Xbox);
        assert_eq!(
            pads[0].xinput_slot, None,
            "Dolphin gets SDL/0/<name> on macOS"
        );
    }
}
