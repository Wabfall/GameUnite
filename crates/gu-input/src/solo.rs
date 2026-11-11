//! Select (Surprise me) and Menu act when released, and only if nothing else was pressed while
//! they were held (spec §7.3): Moonlight's combos and the exit combo never trigger them.

use crate::Nav;

#[derive(Debug, Default)]
pub struct SoloButtons {
    held: Option<Nav>,
    spoiled: bool,
}

impl SoloButtons {
    /// `select`, `menu`: those buttons now; `others`: any other button or stick direction now.
    pub fn update(&mut self, select: bool, menu: bool, others: bool) -> Option<Nav> {
        let Some(held) = self.held else {
            if select || menu {
                self.held = Some(if select { Nav::Select } else { Nav::Menu });
                self.spoiled = others || (select && menu);
            }
            return None;
        };
        let other_solo = if held == Nav::Select { menu } else { select };
        if others || other_solo {
            self.spoiled = true;
        }
        if select || menu {
            return None;
        }
        self.held = None;
        (!std::mem::take(&mut self.spoiled)).then_some(held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(select, menu, others)` frames; returns what was emitted.
    fn run(frames: &[(bool, bool, bool)]) -> Vec<Nav> {
        let mut s = SoloButtons::default();
        frames
            .iter()
            .filter_map(|&(sel, menu, others)| s.update(sel, menu, others))
            .collect()
    }

    const N: (bool, bool, bool) = (false, false, false);
    const SEL: (bool, bool, bool) = (true, false, false);
    const MENU: (bool, bool, bool) = (false, true, false);

    #[test]
    fn fires_on_release() {
        assert_eq!(run(&[SEL, SEL, N]), vec![Nav::Select]);
        assert_eq!(run(&[MENU, N]), vec![Nav::Menu]);
        assert_eq!(run(&[SEL]), vec![], "not while held");
    }

    #[test]
    fn another_button_cancels() {
        assert_eq!(run(&[SEL, (true, false, true), SEL, N]), vec![]);
        assert_eq!(run(&[(true, false, true), N]), vec![], "pressed together");
        assert_eq!(
            run(&[SEL, (true, true, false), N]),
            vec![],
            "Select + Start"
        );
        assert_eq!(
            run(&[MENU, (false, true, true), N, MENU, N]),
            vec![Nav::Menu],
            "the next press is clean"
        );
    }
}
