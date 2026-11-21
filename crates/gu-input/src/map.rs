//! From physical buttons (by position) to navigation commands.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    Favorite,
    Sound,
    TabPrev,
    TabNext,
    PagePrev,
    PageNext,
    Menu,
    Select,
}

impl Nav {
    pub const ALL: [Nav; 14] = [
        Nav::Up,
        Nav::Down,
        Nav::Left,
        Nav::Right,
        Nav::Accept,
        Nav::Back,
        Nav::Favorite,
        Nav::Sound,
        Nav::TabPrev,
        Nav::TabNext,
        Nav::PagePrev,
        Nav::PageNext,
        Nav::Menu,
        Nav::Select,
    ];

    pub fn repeats(self) -> bool {
        matches!(self, Nav::Up | Nav::Down | Nav::Left | Nav::Right)
    }

    /// Name used in `settings.json` and by the interface.
    pub fn as_str(self) -> &'static str {
        match self {
            Nav::Up => "up",
            Nav::Down => "down",
            Nav::Left => "left",
            Nav::Right => "right",
            Nav::Accept => "accept",
            Nav::Back => "back",
            Nav::Favorite => "favorite",
            Nav::Sound => "sound",
            Nav::TabPrev => "tab_prev",
            Nav::TabNext => "tab_next",
            Nav::PagePrev => "page_prev",
            Nav::PageNext => "page_next",
            Nav::Menu => "menu",
            Nav::Select => "select",
        }
    }

    pub fn parse(s: &str) -> Option<Nav> {
        Nav::ALL.into_iter().find(|n| n.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PadKind {
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}

impl PadKind {
    pub const ALL: [PadKind; 4] = [
        PadKind::Xbox,
        PadKind::PlayStation,
        PadKind::Nintendo,
        PadKind::Generic,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PadKind::Xbox => "xbox",
            PadKind::PlayStation => "playstation",
            PadKind::Nintendo => "nintendo",
            PadKind::Generic => "generic",
        }
    }

    pub fn parse(s: &str) -> Option<PadKind> {
        PadKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Buttons by position, whatever is printed on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Btn {
    South,
    East,
    West,
    North,
    Lb,
    Rb,
    Lt,
    Rt,
    Start,
    Select,
    Up,
    Down,
    Left,
    Right,
    L3,
    R3,
}

impl Btn {
    pub const ALL: [Btn; 16] = [
        Btn::South,
        Btn::East,
        Btn::West,
        Btn::North,
        Btn::Lb,
        Btn::Rb,
        Btn::Lt,
        Btn::Rt,
        Btn::Start,
        Btn::Select,
        Btn::Up,
        Btn::Down,
        Btn::Left,
        Btn::Right,
        Btn::L3,
        Btn::R3,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Btn::South => "south",
            Btn::East => "east",
            Btn::West => "west",
            Btn::North => "north",
            Btn::Lb => "lb",
            Btn::Rb => "rb",
            Btn::Lt => "lt",
            Btn::Rt => "rt",
            Btn::Start => "start",
            Btn::Select => "select",
            Btn::Up => "up",
            Btn::Down => "down",
            Btn::Left => "left",
            Btn::Right => "right",
            Btn::L3 => "l3",
            Btn::R3 => "r3",
        }
    }

    pub fn parse(s: &str) -> Option<Btn> {
        Btn::ALL.into_iter().find(|b| b.as_str() == s)
    }

    /// Cross directions: always navigation, never remapped.
    pub fn direction(self) -> Option<Nav> {
        match self {
            Btn::Up => Some(Nav::Up),
            Btn::Down => Some(Nav::Down),
            Btn::Left => Some(Nav::Left),
            Btn::Right => Some(Nav::Right),
            _ => None,
        }
    }
}

/// Keep in sync with `PadEvents.kt` (Android).
const XBOX_NAMES: &[&str] = &[
    "xbox",
    "xinput",
    // The Deck's pads, and the virtual Xbox pad Steam Input presents for them.
    "steam deck",
    "steam controller",
    "steam virtual gamepad",
    // Built-in pads of handhelds and third-party pads printed A/B/X/Y in the Xbox positions.
    "ayn",
    "odin",
    "thor",
    "retroid",
    "anbernic",
    "ayaneo",
    "gpd",
    "legion",
    "rog ally",
    "claw",
    "onexplayer",
    "logitech g cloud",
    "razer kishi",
    "backbone",
    "gamesir",
    "flydigi",
    "powera",
];
const PLAYSTATION_NAMES: &[&str] = &["ps3", "ps4", "ps5", "dualsense", "dualshock", "playstation"];
const NINTENDO_NAMES: &[&str] = &["nintendo", "pro controller", "joy-con", "8bitdo", "switch"];

pub fn pad_kind(vendor: Option<u16>, product: Option<u16>, name: &str) -> PadKind {
    let n = name.to_lowercase();
    // GameCube pads (Nintendo's WUP-028 adapter and its clones): A is the big south button, so
    // neither the Nintendo glyphs nor the Nintendo confirm swap fit.
    if (vendor == Some(0x057e) && product == Some(0x0337)) || n.contains("gamecube") {
        return PadKind::Generic;
    }
    match vendor {
        Some(0x045e) => return PadKind::Xbox,
        Some(0x054c) => return PadKind::PlayStation,
        Some(0x057e) => return PadKind::Nintendo,
        _ => {}
    }
    let has = |list: &[&str]| list.iter().any(|w| n.contains(w));
    if has(XBOX_NAMES) {
        PadKind::Xbox
    } else if has(PLAYSTATION_NAMES) {
        PadKind::PlayStation
    } else if has(NINTENDO_NAMES) {
        PadKind::Nintendo
    } else {
        PadKind::Generic
    }
}

/// Default action of a button; L3 and R3 have none.
pub fn nav_for(btn: Btn, kind: PadKind, nintendo_confirm_east: bool) -> Option<Nav> {
    let swap = kind == PadKind::Nintendo && nintendo_confirm_east;
    Some(match btn {
        Btn::South if swap => Nav::Back,
        Btn::East if swap => Nav::Accept,
        Btn::South => Nav::Accept,
        Btn::East => Nav::Back,
        Btn::North => Nav::Favorite,
        Btn::West => Nav::Sound,
        Btn::Lb => Nav::TabPrev,
        Btn::Rb => Nav::TabNext,
        Btn::Lt => Nav::PagePrev,
        Btn::Rt => Nav::PageNext,
        Btn::Start => Nav::Menu,
        Btn::Select => Nav::Select,
        Btn::Up => Nav::Up,
        Btn::Down => Nav::Down,
        Btn::Left => Nav::Left,
        Btn::Right => Nav::Right,
        Btn::L3 | Btn::R3 => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_kinds() {
        assert_eq!(
            pad_kind(Some(0x045e), None, "Xbox Wireless Controller"),
            PadKind::Xbox
        );
        assert_eq!(
            pad_kind(Some(0x054c), None, "Wireless Controller"),
            PadKind::PlayStation
        );
        assert_eq!(
            pad_kind(Some(0x057e), None, "Pro Controller"),
            PadKind::Nintendo
        );
        assert_eq!(pad_kind(None, None, "Xbox 360 Controller"), PadKind::Xbox);
        assert_eq!(pad_kind(None, None, "PS4 Controller"), PadKind::PlayStation);
        assert_eq!(
            pad_kind(None, None, "DualSense Wireless Controller"),
            PadKind::PlayStation
        );
        assert_eq!(
            pad_kind(Some(0x1234), None, "Generic USB"),
            PadKind::Generic
        );
        assert_eq!(
            pad_kind(None, None, "Steam Deck Controller"),
            PadKind::Xbox,
            "the Deck's built-in pad has ABXY positions"
        );
        assert_eq!(pad_kind(None, None, "Steam Virtual Gamepad"), PadKind::Xbox);
        assert_eq!(pad_kind(None, None, "Steam Controller"), PadKind::Xbox);
        assert_eq!(
            pad_kind(Some(0x057e), Some(0x0337), "WUP-028"),
            PadKind::Generic,
            "GameCube: A is south, no Nintendo swap"
        );
        assert_eq!(
            pad_kind(
                Some(0x0079),
                Some(0x1846),
                "Mayflash GameCube Controller Adapter"
            ),
            PadKind::Generic
        );
        assert_eq!(pad_kind(None, None, "8BitDo Pro 2"), PadKind::Nintendo);
        assert_eq!(pad_kind(None, None, "AYN Thor Controller"), PadKind::Xbox);
        assert_eq!(pad_kind(None, None, "GameSir G7 SE"), PadKind::Xbox);
        assert_eq!(
            pad_kind(Some(0x0f0d), None, "HORI Wireless Switch Pad"),
            PadKind::Nintendo
        );
    }

    #[test]
    fn nintendo_swaps_confirm_and_back() {
        let n = |b, k, e| nav_for(b, k, e).unwrap();
        assert_eq!(n(Btn::South, PadKind::Xbox, true), Nav::Accept);
        assert_eq!(n(Btn::East, PadKind::Xbox, true), Nav::Back);
        assert_eq!(n(Btn::East, PadKind::Nintendo, true), Nav::Accept);
        assert_eq!(n(Btn::South, PadKind::Nintendo, true), Nav::Back);
        assert_eq!(n(Btn::South, PadKind::Nintendo, false), Nav::Accept);
        assert_eq!(n(Btn::North, PadKind::Nintendo, true), Nav::Favorite);
        assert_eq!(n(Btn::West, PadKind::PlayStation, true), Nav::Sound);
        assert_eq!(n(Btn::Lb, PadKind::Xbox, true), Nav::TabPrev);
        assert_eq!(n(Btn::Rt, PadKind::Xbox, true), Nav::PageNext);
        assert_eq!(n(Btn::Start, PadKind::Xbox, true), Nav::Menu);
        assert_eq!(n(Btn::Up, PadKind::Xbox, true), Nav::Up);
        assert_eq!(nav_for(Btn::L3, PadKind::Xbox, true), None);
    }

    #[test]
    fn names_round_trip() {
        for b in Btn::ALL {
            assert_eq!(Btn::parse(b.as_str()), Some(b));
            assert_eq!(
                serde_json::to_string(&b).unwrap(),
                format!("\"{}\"", b.as_str())
            );
        }
        for n in Nav::ALL {
            assert_eq!(Nav::parse(n.as_str()), Some(n));
            assert_eq!(
                serde_json::to_string(&n).unwrap(),
                format!("\"{}\"", n.as_str())
            );
        }
        for k in PadKind::ALL {
            assert_eq!(PadKind::parse(k.as_str()), Some(k));
            assert_eq!(
                serde_json::to_string(&k).unwrap(),
                format!("\"{}\"", k.as_str())
            );
        }
        assert_eq!(Btn::parse("x"), None);
        assert_eq!(Btn::Left.direction(), Some(Nav::Left));
        assert_eq!(Btn::Start.direction(), None);
    }

    #[test]
    fn only_directions_repeat() {
        assert!(Nav::Up.repeats() && Nav::Right.repeats());
        assert!(!Nav::Accept.repeats() && !Nav::TabNext.repeats());
    }
}
