//! Titles read from ROM file names: `1324 - Pokemon Alpha Sapphire (Europe) (En,Fr).3ds` is
//! "Pokemon Alpha Sapphire". Shared by the importer, the scraper and the collections, so a file
//! name means the same thing everywhere.

/// Lower case without the usual Latin accents.
pub fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'æ' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'œ' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

/// Words of a title: folded, letters and digits only. `Yoshi's` is one word.
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars().flat_map(char::to_lowercase).map(fold) {
        // macOS writes `é` as `e` and a combining accent in file names.
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        if c.is_alphanumeric() {
            cur.push(c);
        } else if !matches!(c, '\'' | '’') && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// What the copies of a game share: its words, without the region or version in brackets that
/// tells them apart (`God of War II (USA)` and `God of War II (Europe)`).
pub fn copy_key(name: &str) -> String {
    let bare = name.split(['(', '[']).next().unwrap_or(name);
    let key = words(bare).join(" ");
    if key.is_empty() {
        words(name).join(" ")
    } else {
        key
    }
}

/// The file name of a library path, without its extension (`sub/Game (USA).zip` → `Game (USA)`).
/// Only a real extension goes: `Mario Bros. U` keeps its end.
pub fn stem(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    match file.rfind('.') {
        Some(i)
            if i > 0
                && (1..=11).contains(&(file.len() - i - 1))
                && file[i + 1..].chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            &file[..i]
        }
        _ => file,
    }
}

/// What the `(…)` and `[…]` groups of a file name say, in order.
pub fn tags(stem: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut open: Option<(usize, char)> = None;
    for (i, c) in stem.char_indices() {
        match (open, c) {
            (None, '(') => open = Some((i + 1, ')')),
            (None, '[') => open = Some((i + 1, ']')),
            (Some((start, close)), c) if c == close => {
                out.push(stem[start..i].trim());
                open = None;
            }
            _ => {}
        }
    }
    out
}

fn without_tags(stem: &str) -> String {
    let mut out = String::with_capacity(stem.len());
    let mut close: Option<char> = None;
    for c in stem.chars() {
        match close {
            Some(end) => {
                if c == end {
                    close = None;
                    out.push(' ');
                }
            }
            None => match c {
                '(' => close = Some(')'),
                '[' => close = Some(']'),
                c => out.push(c),
            },
        }
    }
    out
}

/// What follows a disc's serial number: `BCES00301 - Ratchet & Clank`, `BLES01437-[SSX(TM)]`.
fn after_serial(stem: &str) -> Option<&str> {
    let (maker, rest) = stem.split_at_checked(4)?;
    let rest = rest.strip_prefix(['-', '_']).unwrap_or(rest);
    let (number, rest) = rest.split_at_checked(5)?;
    let serial = maker.bytes().all(|b| b.is_ascii_uppercase())
        && number.bytes().all(|b| b.is_ascii_digit())
        && rest.starts_with([' ', '-', '_', '[']);
    let title = rest.trim_matches([' ', '-', '_']);
    // The whole title in brackets.
    let title = title
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .filter(|t| !t.contains(['[', ']']))
        .unwrap_or(title);
    (serial && !without_tags(title).trim().is_empty()).then_some(title)
}

/// The title a file name carries: no region, language or dump tag, no serial or release number,
/// and `_` read as a space. The stem itself when nothing else would be left.
pub fn clean(stem: &str) -> String {
    let mut text = without_tags(after_serial(stem).unwrap_or(stem));
    if !text.trim().contains(' ') {
        text = text.replace('_', " ");
    } else {
        text = text.replace("_ ", " ").replace(" _", " ");
    }
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // A release number: `0005 - Super Mario 3D Land`.
    if let Some((number, rest)) = text.split_once(" - ") {
        if number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit()) && !rest.is_empty() {
            text = rest.to_string();
        }
    }
    let text = article_first(text.trim_matches([' ', '-', '_']));
    if text.is_empty() {
        stem.to_string()
    } else {
        text
    }
}

/// `Legend of Zelda, The - A Link to the Past` → `The Legend of Zelda - A Link to the Past`.
fn article_first(title: &str) -> String {
    const ARTICLES: [&str; 13] = [
        "The", "A", "An", "Le", "La", "Les", "L'", "El", "Los", "Las", "Der", "Die", "Das",
    ];
    let (main, rest) = match title.find(" - ") {
        Some(i) => title.split_at(i),
        None => (title, ""),
    };
    match main.rsplit_once(", ") {
        Some((name, article)) if ARTICLES.contains(&article) => {
            let space = if article.ends_with('\'') { "" } else { " " };
            format!("{article}{space}{name}{rest}")
        }
        _ => title.to_string(),
    }
}

/// A key equal for two files of the same title: `Pokémon - Ruby (USA)` and `Pokemon Ruby [!]`.
pub fn key(stem: &str) -> String {
    words(&clean(stem)).concat()
}

/// A ROM hack says so in a tag: `(Hack)`, `[Hack by …]`, `(Romhack)`.
pub fn is_hack(stem: &str) -> bool {
    tags(stem).iter().any(|t| {
        words(t)
            .iter()
            .any(|w| matches!(w.as_str(), "hack" | "romhack" | "hackrom"))
    })
}

/// The name a ROM hack shows: its own. Metadata sites only know the original game, so a name
/// that lacks a word of the file's title (`Pokémon Platinum` for `Renegade Platinum`) gives way
/// to the file's. `None` when `name` is already the hack's name, or the file is not a hack.
pub fn hack_name(stem: &str, name: &str) -> Option<String> {
    if !is_hack(stem) {
        return None;
    }
    let title = clean(stem);
    let known = words(name);
    if words(&title).iter().all(|w| known.contains(w)) {
        // A name that is the raw file name is not one a person chose.
        return (name == stem).then_some(title);
    }
    Some(
        title
            .replacen("Pokemon - ", "Pokémon ", 1)
            .replacen("Pokemon ", "Pokémon ", 1),
    )
}

/// Disc number of a file or folder name, and the name without it: `Lost Odyssey (Disc 2)`,
/// `Driver 2 [Disc1] [SLUS-01161]`, `FF9 CD3`. The rest is compared by title, as dump tags
/// change from one disc to the next.
pub fn disc(stem: &str) -> Option<(String, u32)> {
    if let Some(n) = tags(stem).into_iter().find_map(disc_number) {
        return Some((key(stem), n));
    }
    let title = clean(stem);
    let (base, n) = trailing_disc(&title)?;
    Some((words(base).concat(), n))
}

/// `Disc 1`, `CD2`, `Disk 1 of 4`; not `CD32` nor `Disc 1 Bonus`.
fn disc_number(t: &str) -> Option<u32> {
    let t = t.trim().to_lowercase();
    let rest = ["disc", "disk", "disque", "cd", "dvd"]
        .iter()
        .find_map(|p| t.strip_prefix(p))?
        .trim_start_matches([' ', '-', '_', '.']);
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = &rest[digits.len()..];
    if !after.is_empty() && !after.trim_start().starts_with("of ") {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=20).contains(n))
}

fn trailing_disc(title: &str) -> Option<(&str, u32)> {
    let (base, last) = title.rsplit_once(' ')?;
    if let Some(n) = disc_number(last) {
        return Some((base, n));
    }
    let (base, word) = base.rsplit_once(' ')?;
    Some((base, disc_number(&format!("{word} {last}"))?))
}

/// A game's name without its disc number: `Lost Odyssey (Disc 1)` → `Lost Odyssey`.
pub fn without_disc(name: &str) -> String {
    for t in tags(name) {
        if disc_number(t).is_some() {
            let cut = name
                .replacen(&format!("({t})"), "", 1)
                .replacen(&format!("[{t}]"), "", 1);
            return cut.split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }
    match trailing_disc(name) {
        Some((base, _)) => base.trim_end_matches([' ', '-']).to_string(),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_a_game_share_their_key() {
        assert_eq!(
            copy_key("God of War II (USA)"),
            copy_key("God of War II (Europe) [v2]")
        );
        assert_ne!(copy_key("God of War"), copy_key("God of War II"));
        assert_eq!(copy_key("(Untitled)"), "untitled");
    }

    #[test]
    fn a_trailing_article_goes_back_in_front() {
        assert_eq!(
            clean("Legend of Zelda, The (Europe)"),
            "The Legend of Zelda"
        );
        assert_eq!(
            clean("Legend of Zelda, The - A Link to the Past (USA)"),
            "The Legend of Zelda - A Link to the Past"
        );
        assert_eq!(clean("Aventure, L' (France)"), "L'Aventure");
        assert_eq!(clean("Ico, Shadow"), "Ico, Shadow");
        assert_eq!(key("Legend of Zelda, The"), key("The Legend of Zelda"));
    }

    #[test]
    fn a_serial_number_is_not_the_title() {
        for (file, title) in [
            (
                "BCES00301 - Ratchet & Clank- Quest for Booty",
                "Ratchet & Clank- Quest for Booty",
            ),
            ("BLES01437-[SSX(TM)]", "SSX"),
            ("SLUS-20138 (1.02)", "SLUS-20138"),
            ("SLES_52585", "SLES 52585"),
            ("FIFA 12345 Goals", "FIFA 12345 Goals"),
            ("Wipeout", "Wipeout"),
        ] {
            assert_eq!(clean(file), title);
        }
    }

    #[test]
    fn decomposed_accents_are_the_same_word() {
        assert_eq!(words("Poke\u{301}mon Rubis"), words("Pokémon Rubis"));
    }

    #[test]
    fn stems_lose_only_a_real_extension() {
        assert_eq!(stem("sub/Game (USA).zip"), "Game (USA)");
        assert_eq!(
            stem("New Super Mario Bros. U Deluxe"),
            "New Super Mario Bros. U Deluxe"
        );
        assert_eq!(stem(".hidden"), ".hidden");
    }

    #[test]
    fn titles_lose_tags_and_release_numbers() {
        assert_eq!(
            clean("1324 - Pokemon Alpha Sapphire (Europe) (En,Ja,Fr)"),
            "Pokemon Alpha Sapphire"
        );
        assert_eq!(
            clean("Yoshis_Crafted_World_[01006000040C2000][v0]"),
            "Yoshis Crafted World"
        );
        assert_eq!(clean("1942 (Japan, USA)"), "1942");
        assert_eq!(clean("2048"), "2048");
        assert_eq!(clean("(Untitled)"), "(Untitled)");
        assert_eq!(key("Pokémon - Ruby (USA)"), key("Pokemon Ruby [!]"));
    }

    #[test]
    fn hacks_show_their_own_name() {
        let own = |stem: &str, name: &str| hack_name(stem, name);
        assert_eq!(
            own(
                "Pokemon - Renegade Platinum (USA) (Hack)",
                "Pokémon Platinum Version"
            )
            .as_deref(),
            Some("Pokémon Renegade Platinum")
        );
        assert_eq!(
            own(
                "Pokemon - Blaze Black 2 Redux (USA) (Hack)",
                "Pokémon Black Version 2"
            )
            .as_deref(),
            Some("Pokémon Blaze Black 2 Redux")
        );
        // Already right, or renamed by the player with every word of it.
        assert_eq!(own("Pokemon Lazarus (Hack)", "Pokémon Lazarus"), None);
        assert_eq!(own("Pokemon Lazarus (Hack)", "Pokémon Lazarus (FR)"), None);
        assert_eq!(
            own("Pokemon Lazarus (Hack)", "Pokemon Lazarus (Hack)").as_deref(),
            Some("Pokemon Lazarus")
        );
        // Not a hack: the site's name stays, whatever the language.
        assert_eq!(
            own("Pokemon - Version Diamant (France)", "Pokémon Diamond"),
            None
        );
    }

    #[test]
    fn discs_of_one_game_share_a_key() {
        let one = |s: &str| disc(s).unwrap();
        assert_eq!(one("Lost Odyssey (Disc 1)").1, 1);
        assert_eq!(
            one("Driver 2 [Disc1] [SLUS-01161]").0,
            one("Driver 2 [Disc2] [SLUS-01318]").0
        );
        assert_eq!(one("FF9 CD3"), ("ff9".into(), 3));
        assert_eq!(one("Riven Disc 2").1, 2);
        assert_eq!(one("Game (Disc 1 of 4)").1, 1);
        assert_eq!(without_disc("Lost Odyssey (Disc 1)"), "Lost Odyssey");
        assert_eq!(without_disc("FF9 CD1"), "FF9");
        assert_eq!(without_disc("Riven - Disc 1"), "Riven");
        assert_eq!(without_disc("Sonic CD"), "Sonic CD");
        assert_eq!(disc("GOW 2 - Bonus Disc (DVD-Movie)"), None);
        assert_eq!(disc("Sonic CD (USA)"), None);
        assert_eq!(disc("Rival Schools (USA) (Arcade Disc)"), None);
    }
}
