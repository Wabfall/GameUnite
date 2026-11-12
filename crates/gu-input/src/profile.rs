//! Gamepad profiles (spec §10.4): which action each button does, per kind of pad.
//! The cross and the left stick always navigate; every other button can be remapped.

use crate::{nav_for, Btn, Nav, PadKind};
use std::collections::{BTreeMap, HashMap};

pub const REMAP_BUTTONS: [Btn; 12] = [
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
    Btn::L3,
    Btn::R3,
];

pub const REMAP_ACTIONS: [Nav; 10] = [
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

/// Button → action; a button without an entry does nothing, an action has one button at most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    map: HashMap<Btn, Nav>,
}

impl Profile {
    pub fn default_for(kind: PadKind, confirm_east: bool) -> Self {
        let map = REMAP_BUTTONS
            .iter()
            .filter_map(|&b| nav_for(b, kind, confirm_east).map(|n| (b, n)))
            .collect();
        Self { map }
    }

    /// The stored profile (`button → action` names) when it is valid, else the default.
    pub fn from_stored(
        kind: PadKind,
        confirm_east: bool,
        stored: Option<&BTreeMap<String, String>>,
    ) -> Self {
        match stored {
            Some(m) if Self::check(m).is_ok() => Self {
                map: m
                    .iter()
                    .filter_map(|(b, n)| Some((Btn::parse(b)?, Nav::parse(n)?)))
                    .collect(),
            },
            _ => Self::default_for(kind, confirm_east),
        }
    }

    /// Refusals: `button` (unknown or not remappable), `action` (same), `twice` (an action on
    /// two buttons), `accept_back` (Accept or Back missing).
    pub fn check(m: &BTreeMap<String, String>) -> Result<(), &'static str> {
        let mut seen: Vec<Nav> = Vec::new();
        for (b, n) in m {
            Btn::parse(b)
                .filter(|b| REMAP_BUTTONS.contains(b))
                .ok_or("button")?;
            let n = Nav::parse(n)
                .filter(|n| REMAP_ACTIONS.contains(n))
                .ok_or("action")?;
            if seen.contains(&n) {
                return Err("twice");
            }
            seen.push(n);
        }
        if !seen.contains(&Nav::Accept) || !seen.contains(&Nav::Back) {
            return Err("accept_back");
        }
        Ok(())
    }

    pub fn nav(&self, b: Btn) -> Option<Nav> {
        self.map.get(&b).copied()
    }

    pub fn button_for(&self, n: Nav) -> Option<Btn> {
        self.map.iter().find(|(_, v)| **v == n).map(|(b, _)| *b)
    }

    /// `btn` now does `action`; the button that did it takes `btn`'s old action.
    pub fn assign(&mut self, btn: Btn, action: Nav) {
        let old = self.nav(btn);
        if let Some(prev) = self.button_for(action).filter(|p| *p != btn) {
            match old {
                Some(o) => {
                    self.map.insert(prev, o);
                }
                None => {
                    self.map.remove(&prev);
                }
            }
        }
        self.map.insert(btn, action);
    }

    /// `button → action`, as stored in `settings.json`.
    pub fn to_stored(&self) -> BTreeMap<String, String> {
        self.map
            .iter()
            .map(|(b, n)| (b.as_str().to_string(), n.as_str().to_string()))
            .collect()
    }

    /// `action → button`, for the glyphs of the interface.
    pub fn actions(&self) -> BTreeMap<String, String> {
        self.map
            .iter()
            .map(|(b, n)| (n.as_str().to_string(), b.as_str().to_string()))
            .collect()
    }
}

/// Two distinct remappable buttons: the exit combo (spec §6.2).
pub fn check_exit_buttons(b: &[String]) -> Result<[Btn; 2], &'static str> {
    let [a, c] = b else {
        return Err("two");
    };
    let parse = |s: &String| {
        Btn::parse(s)
            .filter(|x| REMAP_BUTTONS.contains(x))
            .ok_or("button")
    };
    let (a, c) = (parse(a)?, parse(c)?);
    if a == c {
        return Err("same");
    }
    Ok([a, c])
}

/// Everything the gamepad thread needs; changed while it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct InputConfig {
    pub confirm_east: bool,
    profiles: HashMap<PadKind, Profile>,
    pub exit: [Btn; 2],
}

impl Default for InputConfig {
    fn default() -> Self {
        Self::new(true, &BTreeMap::new(), &["select".into(), "start".into()])
    }
}

impl InputConfig {
    pub fn new(
        confirm_east: bool,
        stored: &BTreeMap<String, BTreeMap<String, String>>,
        exit: &[String],
    ) -> Self {
        let profiles = PadKind::ALL
            .iter()
            .map(|&k| {
                (
                    k,
                    Profile::from_stored(k, confirm_east, stored.get(k.as_str())),
                )
            })
            .collect();
        Self {
            confirm_east,
            profiles,
            exit: check_exit_buttons(exit).unwrap_or([Btn::Select, Btn::Start]),
        }
    }

    pub fn profile(&self, kind: PadKind) -> &Profile {
        &self.profiles[&kind]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn stored(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(b, n)| (b.to_string(), n.to_string()))
            .collect()
    }

    #[test]
    fn defaults_follow_positions_and_the_nintendo_swap() {
        let x = Profile::default_for(PadKind::Xbox, true);
        assert_eq!(x.nav(Btn::South), Some(Nav::Accept));
        assert_eq!(x.nav(Btn::Start), Some(Nav::Menu));
        assert_eq!(x.nav(Btn::L3), None);
        let n = Profile::default_for(PadKind::Nintendo, true);
        assert_eq!(n.button_for(Nav::Accept), Some(Btn::East));
        assert_eq!(n.button_for(Nav::Back), Some(Btn::South));
    }

    #[test]
    fn assigning_swaps_with_the_previous_button() {
        let mut p = Profile::default_for(PadKind::Xbox, true);
        p.assign(Btn::West, Nav::Favorite);
        assert_eq!(p.nav(Btn::West), Some(Nav::Favorite));
        assert_eq!(p.nav(Btn::North), Some(Nav::Sound), "Y took X's old action");
        p.assign(Btn::L3, Nav::Accept);
        assert_eq!(p.nav(Btn::L3), Some(Nav::Accept));
        assert_eq!(p.nav(Btn::South), None, "L3 had nothing to give back");
        p.assign(Btn::L3, Nav::Accept);
        assert_eq!(
            p.nav(Btn::L3),
            Some(Nav::Accept),
            "same button: nothing changes"
        );
        assert!(Profile::check(&p.to_stored()).is_ok());
    }

    #[test]
    fn stored_profiles_are_checked() {
        let ok = stored(&[("south", "accept"), ("east", "back"), ("north", "favorite")]);
        assert!(Profile::check(&ok).is_ok());
        let p = Profile::from_stored(PadKind::Xbox, true, Some(&ok));
        assert_eq!(
            p.nav(Btn::West),
            None,
            "a stored profile replaces the default"
        );
        assert_eq!(p.actions()["favorite"], "north");
        assert_eq!(
            Profile::check(&stored(&[("south", "accept")])),
            Err("accept_back")
        );
        assert_eq!(
            Profile::check(&stored(&[
                ("south", "accept"),
                ("east", "back"),
                ("up", "menu")
            ])),
            Err("button")
        );
        assert_eq!(
            Profile::check(&stored(&[
                ("south", "accept"),
                ("east", "back"),
                ("west", "up")
            ])),
            Err("action")
        );
        assert_eq!(
            Profile::check(&stored(&[
                ("south", "accept"),
                ("east", "back"),
                ("west", "accept")
            ])),
            Err("twice")
        );
        let broken = stored(&[("south", "accept")]);
        assert_eq!(
            Profile::from_stored(PadKind::Xbox, true, Some(&broken)),
            Profile::default_for(PadKind::Xbox, true),
            "an invalid profile falls back to the default"
        );
    }

    #[test]
    fn config_has_every_kind_and_the_exit_buttons() {
        let mut profiles = BTreeMap::new();
        profiles.insert(
            "xbox".to_string(),
            stored(&[("north", "accept"), ("east", "back")]),
        );
        let c = InputConfig::new(true, &profiles, &["lb".into(), "rb".into()]);
        assert_eq!(c.profile(PadKind::Xbox).nav(Btn::North), Some(Nav::Accept));
        assert_eq!(
            c.profile(PadKind::Nintendo).nav(Btn::East),
            Some(Nav::Accept)
        );
        assert_eq!(c.exit, [Btn::Lb, Btn::Rb]);
        let d = InputConfig::default();
        assert_eq!(d.exit, [Btn::Select, Btn::Start]);
        assert_eq!(
            check_exit_buttons(&["select".into(), "start".into()]),
            Ok([Btn::Select, Btn::Start])
        );
        assert_eq!(
            check_exit_buttons(&["select".into(), "select".into()]),
            Err("same")
        );
        assert_eq!(check_exit_buttons(&["select".into()]), Err("two"));
        assert_eq!(
            check_exit_buttons(&["up".into(), "start".into()]),
            Err("button")
        );
    }
}
