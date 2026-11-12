//! The screen the game will be seen on: the PC's display, or the size a script gave with
//! `--display` (a Moonlight client). Spec emulation §7.1.

use crate::hardware::{Display, HardwareProbe};
use std::path::Path;

pub fn parse(s: &str) -> Option<Display> {
    let (size, hz) = s.split_once('@').unwrap_or((s, "60"));
    let (w, h) = size.split_once('x')?;
    Some(Display {
        width: w.trim().parse().ok()?,
        height: h.trim().parse().ok()?,
        hz: hz.trim().parse().ok()?,
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    width: u32,
    height: u32,
    hz: u32,
}

pub fn set_override(file: &Path, d: Option<Display>) -> std::io::Result<()> {
    match d {
        None => match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
        Some(d) => {
            let text = serde_json::to_string(&Saved {
                width: d.width,
                height: d.height,
                hz: d.hz,
            })
            .map_err(std::io::Error::other)?;
            gu_emu::apply::write_atomic(file, &text)
        }
    }
}

/// The override if set, else the probe, else 1920×1080 at 60 Hz.
pub fn current(probe: &dyn HardwareProbe, file: &Path) -> Display {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str::<Saved>(&s).ok())
        .map(|s| Display {
            width: s.width,
            height: s.height,
            hz: s.hz,
        })
        .or_else(|| probe.display())
        .unwrap_or(Display {
            width: 1920,
            height: 1080,
            hz: 60,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        assert_eq!(
            parse("1920x1080@60"),
            Some(Display {
                width: 1920,
                height: 1080,
                hz: 60
            })
        );
        assert_eq!(
            parse("2560x1440"),
            Some(Display {
                width: 2560,
                height: 1440,
                hz: 60
            })
        );
        assert_eq!(parse("nope"), None);
    }

    #[test]
    fn the_override_wins_and_can_be_cleared() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("display-target.json");
        struct P;
        impl HardwareProbe for P {
            fn gpu(&self) -> Option<crate::Gpu> {
                None
            }
            fn display(&self) -> Option<Display> {
                Some(Display {
                    width: 3440,
                    height: 1440,
                    hz: 144,
                })
            }
        }
        assert_eq!(current(&P, &f).height, 1440);
        set_override(
            &f,
            Some(Display {
                width: 1920,
                height: 1080,
                hz: 60,
            }),
        )
        .unwrap();
        assert_eq!(current(&P, &f).height, 1080);
        set_override(&f, None).unwrap();
        assert_eq!(current(&P, &f).height, 1440);
    }
}
