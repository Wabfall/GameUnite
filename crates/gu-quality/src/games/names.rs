//! Which patches are widescreen, which are 60 fps, which are never touched.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Widescreen,
    Fps60,
}

const EXCLUDED: &[&str] = &[
    "infinite",
    "cheat",
    "debug",
    "moon jump",
    "max ",
    "all items",
    "unlock all",
    "money",
    "ammo",
    "health",
    "invincib",
];

pub fn kind(name: &str) -> Option<Kind> {
    let n = name.to_lowercase();
    if EXCLUDED.iter().any(|x| n.contains(x)) {
        return None;
    }
    if n.contains("widescreen")
        || n.contains("16:9")
        || n.contains("21:9")
        || n.contains("ultrawide")
    {
        return Some(Kind::Widescreen);
    }
    let fps = regex::Regex::new(r"(unlock(ed)? ?fps|\b60 ?fps\b|\b60 ?hz\b)").expect("regex");
    fps.is_match(&n).then_some(Kind::Fps60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_names() {
        assert_eq!(kind("16:9 Widescreen"), Some(Kind::Widescreen));
        assert_eq!(kind("Widescreen Hack (21:9)"), Some(Kind::Widescreen));
        assert_eq!(kind("Unlock FPS"), Some(Kind::Fps60));
        assert_eq!(kind("60 FPS"), Some(Kind::Fps60));
        assert_eq!(kind("60fps"), Some(Kind::Fps60));
        assert_eq!(kind("Infinite Health"), None);
        assert_eq!(
            kind("Widescreen + Infinite ammo"),
            None,
            "excluded words win"
        );
        assert_eq!(kind("Disable Bloom"), None);
    }
}
