//! Multi-disc playlists: the `.m3u` is the game, its discs are not listed.

pub fn is_m3u(path: &str) -> bool {
    path.to_lowercase().ends_with(".m3u")
}

/// Discs listed in an `.m3u`, relative to the system folder with `/` separators.
/// `m3u_rel` is the playlist's own path relative to the system folder. Blank lines, comments,
/// absolute paths and paths leaving the system folder are skipped.
pub fn m3u_discs(text: &str, m3u_rel: &str) -> Vec<String> {
    let base: Vec<&str> = match m3u_rel.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').collect(),
        None => Vec::new(),
    };
    text.lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let line = line.replace('\\', "/");
            if line.starts_with('/') || line.as_bytes().get(1) == Some(&b':') {
                return None;
            }
            let mut parts: Vec<&str> = base.clone();
            for seg in line.split('/') {
                match seg {
                    "" | "." => {}
                    ".." => {
                        parts.pop()?;
                    }
                    s => parts.push(s),
                }
            }
            Some(parts.join("/"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discs_relative_to_the_playlist() {
        let text = "\u{feff}Game (Disc 1).cue\r\n# comment\n\n  multi\\Game (Disc 2).cue  \n";
        assert_eq!(
            m3u_discs(text, "Game.m3u"),
            vec!["Game (Disc 1).cue", "multi/Game (Disc 2).cue"]
        );
        assert_eq!(
            m3u_discs(
                "../_hidden/multi-disc/A (Disc 1).chd\n./B.chd\n",
                "rpg/A.m3u"
            ),
            vec!["_hidden/multi-disc/A (Disc 1).chd", "rpg/B.chd"]
        );
    }

    #[test]
    fn absolute_paths_and_escapes_are_skipped() {
        let text = "C:\\Games\\x.cue\n/abs.cue\n../../out.cue\n";
        assert!(m3u_discs(text, "sub/A.m3u").is_empty());
    }

    #[test]
    fn m3u_extension() {
        assert!(is_m3u("FF VII.M3U"));
        assert!(!is_m3u("FF VII (Disc 1).cue"));
    }
}
