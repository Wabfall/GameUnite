//! Comparable titles (No-Intro names, LaunchBox names, typed names) and region preferences.

/// Lower case, Latin accents removed.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            'ß' => out.push_str("ss"),
            _ => out.push(c),
        }
    }
    out
}

/// `Legend of Zelda, The - A Link to the Past (USA)` and `The Legend of Zelda: A Link to the
/// Past` give the same key: tags cut, accents folded, `&` = `and`, leading article put back.
pub fn title_key(name: &str) -> String {
    let base = name.split(['(', '[']).next().unwrap_or(name);
    let t = fold(base).replace('&', " and ").replace('_', " ");
    let t = move_article(&t);
    t.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words a store adds after a title: they name an offer, not another game.
const OFFER: &[&str] = &[
    "edition",
    "deluxe",
    "gold",
    "ultimate",
    "standard",
    "complete",
    "definitive",
    "premium",
    "goty",
    "beta",
    "starter",
    "access",
];

/// The key without the words of an offer at its end (`styx shards of darkness deluxe edition`)
/// and with run-together words cut (`KillingFloor2Beta`); `None` when nothing changes.
pub fn plain_key(name: &str) -> Option<String> {
    let mut spaced = String::with_capacity(name.len() + 4);
    let mut last: Option<char> = None;
    for c in name.chars() {
        let cut = last.is_some_and(|l| {
            (l.is_lowercase() && c.is_uppercase())
                || (l.is_alphabetic() != c.is_alphabetic()
                    && l.is_alphanumeric()
                    && c.is_alphanumeric())
        });
        if cut && !name.contains(' ') {
            spaced.push(' ');
        }
        spaced.push(c);
        last = Some(c);
    }
    let key = title_key(&spaced);
    let mut words: Vec<&str> = key.split(' ').collect();
    while words.len() > 1 && words.last().is_some_and(|w| OFFER.contains(w)) {
        words.pop();
    }
    if words.len() > 4 && words.ends_with(&["game", "of", "the", "year"]) {
        words.truncate(words.len() - 4);
    }
    let plain = words.join(" ");
    (plain != title_key(name)).then_some(plain)
}

fn move_article(t: &str) -> String {
    for art in ["the", "a", "an", "le", "la", "les", "l'"] {
        let pat = format!(", {art}");
        if let Some(i) = t.find(&pat) {
            let after = &t[i + pat.len()..];
            let rest = after.trim_start();
            if rest.is_empty() || rest.starts_with(['-', ':']) {
                return format!("{art} {}{after}", &t[..i]);
            }
        }
    }
    t.to_string()
}

/// Words inside `(…)` and `[…]`: `USA`, `En`, `Fr`, `Rev 1`…
pub fn tags(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    for c in name.chars() {
        match c {
            '(' | '[' => {
                depth += 1;
                cur.clear();
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                out.extend(
                    cur.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                );
                cur.clear();
            }
            _ if depth > 0 => cur.push(c),
            _ => {}
        }
    }
    out
}

/// No-Intro region words of a preference code.
pub fn region_words(code: &str) -> &'static [&'static str] {
    match code {
        "fr" => &["France"],
        "eu" => &["Europe"],
        "us" => &["USA"],
        "wor" => &["World"],
        "jp" => &["Japan"],
        _ => &[],
    }
}

/// Lower is better: rank of the first preferred region in the tags of `name`.
pub fn region_rank(name: &str, regions: &[String]) -> usize {
    let t = tags(name);
    regions
        .iter()
        .position(|r| region_words(r).iter().any(|w| t.iter().any(|x| x == w)))
        .unwrap_or(regions.len())
}

/// libretro thumbnail names replace `` &*/:`<>?\|" `` with `_`.
pub fn libretro_safe(name: &str) -> String {
    name.chars()
        .map(|c| if "&*/:`<>?\\|\"".contains(c) { '_' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_compare() {
        assert_eq!(
            title_key("Legend of Zelda, The - A Link to the Past (USA)"),
            "the legend of zelda a link to the past"
        );
        assert_eq!(
            title_key("The Legend of Zelda: A Link to the Past"),
            "the legend of zelda a link to the past"
        );
        assert_eq!(
            title_key("Pokémon - Version Émeraude (France)"),
            "pokemon version emeraude"
        );
        assert_eq!(title_key("Mario & Luigi [!]"), "mario and luigi");
        assert_eq!(title_key("Final_Fantasy"), "final fantasy");
    }

    #[test]
    fn names_of_an_offer() {
        for (name, plain) in [
            (
                "Styx: Shards of Darkness - Deluxe Edition",
                Some("styx shards of darkness"),
            ),
            ("KillingFloor2Beta", Some("killing floor 2")),
            (
                "The Witcher 3 Game of the Year Edition",
                Some("the witcher 3"),
            ),
            ("Hades", None),
            ("Premium", None),
        ] {
            assert_eq!(plain_key(name).as_deref(), plain, "{name}");
        }
    }

    #[test]
    fn tags_and_regions() {
        assert_eq!(
            tags("Zelda (Europe) (En,Fr,De) [!]"),
            vec!["Europe", "En", "Fr", "De", "!"]
        );
        let regions: Vec<String> = ["fr", "eu", "us"].map(String::from).to_vec();
        assert_eq!(region_rank("X (Europe)", &regions), 1);
        assert_eq!(region_rank("X (USA, Europe)", &regions), 1);
        assert_eq!(region_rank("X (Japan)", &regions), 3);
        assert_eq!(libretro_safe("Q*bert: Rev?"), "Q_bert_ Rev_");
    }
}
