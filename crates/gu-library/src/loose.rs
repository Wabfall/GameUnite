//! What a full-text search misses: words written together (`mariokart`), initials (`gta`,
//! `botw`), a year, a number in the other notation (`ff7` for `Final Fantasy VII`), and a
//! typing mistake when nothing else was found.

use gu_core::title::words;

/// A game as the loose search sees it.
pub struct Title {
    pub id: i64,
    words: Vec<String>,
    system: Vec<String>,
    year: String,
}

impl Title {
    pub fn new(id: i64, name: &str, system: &str, year: &str) -> Self {
        Self {
            id,
            words: words(name),
            system: words(system),
            year: year.to_string(),
        }
    }

    /// How well every word of the query is found (0 is best); `None` when one is not.
    /// `typo` also accepts words one or two letters away.
    pub fn rank(&self, query: &[String], typo: bool) -> Option<u32> {
        if query.is_empty() {
            return None;
        }
        if self.runs_together(&query.concat()) {
            return Some(0);
        }
        query
            .iter()
            .try_fold(0, |worst, q| self.word_rank(q, typo).map(|r| worst.max(r)))
    }

    fn word_rank(&self, q: &str, typo: bool) -> Option<u32> {
        let number = digits(q);
        if self
            .words
            .iter()
            .any(|w| w.starts_with(q) || number.is_some() && digits(w) == number)
        {
            return Some(0);
        }
        if self.runs_together(q) || q == self.year || self.system.iter().any(|w| w.starts_with(q)) {
            return Some(1);
        }
        if q.chars().count() >= 2 {
            let initials = self.initials();
            if initials.starts_with(q) {
                return Some(2);
            }
            if q.chars().count() >= 3 && initials.contains(q) {
                return Some(3);
            }
        }
        (typo && self.words.iter().any(|w| near(q, w))).then_some(4)
    }

    /// `mariokart` in `Super Mario Kart`: from the start of a word, over the next ones.
    fn runs_together(&self, q: &str) -> bool {
        q.chars().count() >= 4
            && (0..self.words.len()).any(|i| self.words[i..].concat().starts_with(q))
    }

    /// `gta5` for `Grand Theft Auto V`; numbers whole, in digits.
    fn initials(&self) -> String {
        self.words
            .iter()
            .map(|w| match digits(w) {
                Some(n) => n.to_string(),
                None => w.chars().take(1).collect(),
            })
            .collect()
    }
}

/// `7` and `vii` are the same number.
fn digits(word: &str) -> Option<u32> {
    if let Ok(n) = word.parse() {
        return Some(n);
    }
    const ROMAN: [&str; 20] = [
        "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv",
        "xv", "xvi", "xvii", "xviii", "xix", "xx",
    ];
    ROMAN.iter().position(|r| *r == word).map(|i| i as u32 + 1)
}

/// `assasin` for `assassins`: a letter missing, added, changed or two swapped (two of them in
/// a long word), the first letter right, the word complete or not.
fn near(q: &str, word: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (q.chars().collect(), word.chars().collect());
    if a.len() < 4 || a.first() != b.first() || digits(q).is_some() {
        return false;
    }
    let max = if a.len() >= 8 { 2 } else { 1 };
    // The start of a longer word too, but not for four letters: `fifa` is not `final`.
    let starts = if a.len() >= 5 {
        a.len() - 1..a.len() + 2
    } else {
        0..0
    };
    starts
        .chain([b.len()])
        .filter(|n| *n <= b.len())
        .any(|n| distance(&a, &b[..n]) <= max)
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let change = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[i - 1][j] + 1)
                .min(row[j - 1] + 1)
                .min(rows[i - 1][j - 1] + change);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            row.push(d);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(q: &str, name: &str, typo: bool) -> Option<u32> {
        Title::new(1, name, "Super Nintendo", "1996").rank(&words(q), typo)
    }

    #[test]
    fn what_players_type() {
        for (q, name) in [
            ("mariokart", "Super Mario Kart"),
            ("mario kart", "MarioKart 64"),
            ("gta", "Grand Theft Auto: San Andreas"),
            ("gta 5", "Grand Theft Auto V"),
            ("gta5", "Grand Theft Auto V"),
            ("ff7", "Final Fantasy VII"),
            ("final fantasy 7", "Final Fantasy VII"),
            ("botw", "The Legend of Zelda: Breath of the Wild"),
            ("1996", "Super Mario RPG"),
            ("mario 1996", "Super Mario RPG"),
            ("streetfighter nintendo", "Street Fighter II"),
        ] {
            assert!(rank(q, name, false).is_some(), "{q} → {name}");
        }
        for (q, name) in [
            ("cars", "Oscar's Garden"),
            ("gta", "Gran Turismo"),
            ("mario", "Donkey Kong"),
            ("ff7", "Final Fantasy VIII"),
        ] {
            assert_eq!(rank(q, name, false), None, "{q} → {name}");
        }
    }

    #[test]
    fn a_typing_mistake() {
        for (q, name) in [
            ("assasin", "Assassin's Creed II"),
            ("assasin creed", "Assassin's Creed II"),
            ("pokmon", "Pokémon Rubis"),
            ("zedla", "The Legend of Zelda"),
            ("castelvanya", "Castlevania"),
        ] {
            assert_eq!(rank(q, name, false), None, "{q}");
            assert!(rank(q, name, true).is_some(), "{q} → {name}");
        }
        for (q, name) in [
            ("halo", "Hello Kitty"),
            ("fifa", "Final Fight"),
            ("1997", "1942"),
        ] {
            assert_eq!(rank(q, name, true), None, "{q} → {name}");
        }
    }
}
