//! From physical buttons (by position) to navigation commands.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, TS)]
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
    pub fn repeats(self) -> bool {
        matches!(self, Nav::Up | Nav::Down | Nav::Left | Nav::Right)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PadKind {
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}

/// Buttons by position, whatever is printed on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
}

pub fn pad_kind(vendor: Option<u16>, name: &str) -> PadKind {
    match vendor {
        Some(0x045e) => return PadKind::Xbox,
        Some(0x054c) => return PadKind::PlayStation,
        Some(0x057e) => return PadKind::Nintendo,
        _ => {}
    }
    let n = name.to_lowercase();
    if n.contains("xbox") || n.contains("xinput") {
        PadKind::Xbox
    } else if n.contains("ps3")
        || n.contains("ps4")
        || n.contains("ps5")
        || n.contains("dualsense")
        || n.contains("dualshock")
        || n.contains("playstation")
    {
        PadKind::PlayStation
    } else if n.contains("nintendo") || n.contains("pro controller") || n.contains("joy-con") {
        PadKind::Nintendo
    } else {
        PadKind::Generic
    }
}

pub fn nav_for(btn: Btn, kind: PadKind, nintendo_confirm_east: bool) -> Nav {
    let swap = kind == PadKind::Nintendo && nintendo_confirm_east;
    match btn {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_kinds() {
        assert_eq!(
            pad_kind(Some(0x045e), "Xbox Wireless Controller"),
            PadKind::Xbox
        );
        assert_eq!(
            pad_kind(Some(0x054c), "Wireless Controller"),
            PadKind::PlayStation
        );
        assert_eq!(pad_kind(Some(0x057e), "Pro Controller"), PadKind::Nintendo);
        assert_eq!(pad_kind(None, "Xbox 360 Controller"), PadKind::Xbox);
        assert_eq!(pad_kind(None, "PS4 Controller"), PadKind::PlayStation);
        assert_eq!(
            pad_kind(None, "DualSense Wireless Controller"),
            PadKind::PlayStation
        );
        assert_eq!(pad_kind(Some(0x1234), "Generic USB"), PadKind::Generic);
    }

    #[test]
    fn nintendo_swaps_confirm_and_back() {
        assert_eq!(nav_for(Btn::South, PadKind::Xbox, true), Nav::Accept);
        assert_eq!(nav_for(Btn::East, PadKind::Xbox, true), Nav::Back);
        assert_eq!(nav_for(Btn::East, PadKind::Nintendo, true), Nav::Accept);
        assert_eq!(nav_for(Btn::South, PadKind::Nintendo, true), Nav::Back);
        assert_eq!(nav_for(Btn::South, PadKind::Nintendo, false), Nav::Accept);
        assert_eq!(nav_for(Btn::North, PadKind::Nintendo, true), Nav::Favorite);
        assert_eq!(nav_for(Btn::West, PadKind::PlayStation, true), Nav::Sound);
        assert_eq!(nav_for(Btn::Lb, PadKind::Xbox, true), Nav::TabPrev);
        assert_eq!(nav_for(Btn::Rt, PadKind::Xbox, true), Nav::PageNext);
        assert_eq!(nav_for(Btn::Start, PadKind::Xbox, true), Nav::Menu);
        assert_eq!(nav_for(Btn::Up, PadKind::Xbox, true), Nav::Up);
    }

    #[test]
    fn nav_serializes_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&Nav::TabPrev).unwrap(),
            "\"tab_prev\""
        );
        assert_eq!(
            serde_json::to_string(&PadKind::PlayStation).unwrap(),
            "\"playstation\""
        );
    }

    #[test]
    fn only_directions_repeat() {
        assert!(Nav::Up.repeats() && Nav::Right.repeats());
        assert!(!Nav::Accept.repeats() && !Nav::TabNext.repeats());
    }
}
