use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PadType {
    Xbox,
    Ps4,
    Ps5,
    SwitchPro,
    Other,
}

/// One pad as SDL sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Pad {
    pub name: String,
    /// GUID with SDL's RawInput driver allowed (xemu, RPCS3, Azahar, Cemu, Ryujinx).
    pub guid_raw: String,
    /// GUID with RawInput off (XInput driver for Xbox pads): Eden.
    pub guid_xinput: String,
    pub vendor: u16,
    pub product: u16,
    pub kind: PadType,
    pub sensors: bool,
    /// Index in SDL's enumeration (RawInput off), as PCSX2 and DuckStation number them.
    pub index: u32,
    /// XInput user slot, for XInput pads (Dolphin's `XInput/<n>/Gamepad`).
    pub xinput_slot: Option<u32>,
    /// macOS decodes this pad itself (Apple's GameController framework): RetroArch reads it
    /// with `mfi`, the others with `hid`. Set by the app (`gu_input::apple_decodes`); false
    /// elsewhere than macOS.
    #[serde(skip)]
    #[ts(skip)]
    pub apple: bool,
    /// SDL's description of the pad (`a:b0,dpup:h0.1,…`): the number of each button, for an
    /// emulator that reads them raw. Empty when SDL has none.
    #[serde(skip)]
    #[ts(skip)]
    pub mapping: String,
}

/// A player and the pad they hold. `n` is 1 to 4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Player {
    pub n: u8,
    pub pad: Pad,
}

/// Buttons by position (Xbox names): `South` is the bottom face button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "PadBtn")]
pub enum Btn {
    South,
    East,
    West,
    North,
    Back,
    Start,
    Lb,
    Rb,
    Lt,
    Rt,
    L3,
    R3,
    Up,
    Down,
    Left,
    Right,
}

/// Common shortcuts (spec emulation §6.3): `modifier` + button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Hotkeys {
    pub modifier: Btn,
    pub menu: Btn,
    pub save: Btn,
    pub load: Btn,
    pub slot_prev: Btn,
    pub slot_next: Btn,
    pub fast_forward: Btn,
    pub rewind: Btn,
    pub pause: Btn,
    pub screenshot: Btn,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            modifier: Btn::Back,
            menu: Btn::North,
            save: Btn::Rb,
            load: Btn::Lb,
            slot_prev: Btn::Left,
            slot_next: Btn::Right,
            fast_forward: Btn::Rt,
            rewind: Btn::Lt,
            pause: Btn::West,
            screenshot: Btn::East,
        }
    }
}

/// The pad button that presses the console's "A" (spec emulation §3, layout): by label for a
/// Nintendo pad on a Nintendo console (A is on the right), by position otherwise.
pub fn confirm_button(pad: PadType, nintendo_console: bool) -> Btn {
    if pad == PadType::SwitchPro && nintendo_console {
        Btn::East
    } else {
        Btn::South
    }
}

/// A GUID with the CRC of the name (characters 4–7) zeroed, as Eden stores it.
pub fn no_crc(guid: &str) -> String {
    if guid.len() != 32 {
        return guid.to_string();
    }
    format!("{}0000{}", &guid[..4], &guid[8..])
}

impl PadType {
    pub fn from_vendor(vendor: u16, sdl_type: i32) -> Self {
        // SDL_GamepadType: 2 XBOX360, 3 XBOXONE, 4 PS3, 5 PS4, 6 PS5, 7 SWITCH_PRO.
        match (sdl_type, vendor) {
            (2 | 3, _) | (_, 0x045e) => PadType::Xbox,
            (5, _) => PadType::Ps4,
            (6, _) => PadType::Ps5,
            (7, _) | (_, 0x057e) => PadType::SwitchPro,
            (_, 0x054c) => PadType::Ps4,
            _ => PadType::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nintendo_pads_on_nintendo_consoles_go_by_label() {
        assert_eq!(confirm_button(PadType::SwitchPro, true), Btn::East);
        assert_eq!(confirm_button(PadType::SwitchPro, false), Btn::South);
        assert_eq!(confirm_button(PadType::Xbox, true), Btn::South);
    }

    #[test]
    fn guid_without_crc() {
        assert_eq!(
            no_crc("030012345e0400008e02000014017801"),
            "030000005e0400008e02000014017801"
        );
        assert_eq!(
            no_crc("0300b7e67e0500000920000000006803"),
            "030000007e0500000920000000006803"
        );
    }

    #[test]
    fn hotkeys_default_to_the_save_nas_memo() {
        let h = Hotkeys::default();
        assert_eq!(
            (h.modifier, h.save, h.load, h.fast_forward),
            (Btn::Back, Btn::Rb, Btn::Lb, Btn::Rt)
        );
    }
}
