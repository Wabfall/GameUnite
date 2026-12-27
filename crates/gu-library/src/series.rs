//! Known game series, found in the titles: `Mario Kart DS`, `Paper Mario` and `Super Mario World`
//! are all Mario games. A table rather than the first words titles share: `Dragon Ball` and
//! `Dragon Quest` are not one series. No metadata source needed, so it works on day one.

use gu_core::title::words;
use std::sync::LazyLock;

/// A series: the name shown, then the words that give it away, folded as `title::words` does.
pub(crate) struct Series {
    pub name: &'static str,
    terms: &'static [&'static str],
}

const fn s(name: &'static str, terms: &'static [&'static str]) -> Series {
    Series { name, terms }
}

pub(crate) const SERIES: &[Series] = &[
    s("Ace Attorney", &["ace attorney"]),
    s("Ace Combat", &["ace combat"]),
    s("Advance Wars", &["advance wars"]),
    s("Age of Empires", &["age of empires"]),
    s("Animal Crossing", &["animal crossing"]),
    s("Assassin's Creed", &["assassins creed"]),
    s("Batman", &["batman"]),
    s("Battlefield", &["battlefield"]),
    s("Bomberman", &["bomberman"]),
    s("Borderlands", &["borderlands"]),
    s("Burnout", &["burnout"]),
    s("Call of Duty", &["call of duty"]),
    s("Castlevania", &["castlevania", "akumajou dracula"]),
    s("Contra", &["contra", "probotector"]),
    s(
        "Crash Bandicoot",
        &["crash bandicoot", "crash team racing", "crash nitro kart"],
    ),
    s("Dark Souls", &["dark souls"]),
    s("Dead or Alive", &["dead or alive"]),
    s("Devil May Cry", &["devil may cry"]),
    s("Donkey Kong", &["donkey kong"]),
    s("Double Dragon", &["double dragon"]),
    s("Dragon Ball", &["dragon ball", "dragonball"]),
    s("Dragon Quest", &["dragon quest", "dragon warrior"]),
    s("Fallout", &["fallout"]),
    s("Far Cry", &["far cry"]),
    s("Fatal Fury", &["fatal fury", "garou"]),
    s("FIFA", &["fifa"]),
    s("Final Fantasy", &["final fantasy"]),
    s("Fire Emblem", &["fire emblem"]),
    s("F-Zero", &["f zero"]),
    s("God of War", &["god of war"]),
    s("Golden Sun", &["golden sun"]),
    s("Gran Turismo", &["gran turismo"]),
    s("Grand Theft Auto", &["grand theft auto", "gta"]),
    s("Guitar Hero", &["guitar hero"]),
    s("Halo", &["halo"]),
    s("Harry Potter", &["harry potter"]),
    s("Inazuma Eleven", &["inazuma eleven"]),
    s(
        "Jak and Daxter",
        &["jak and daxter", "jak ii", "jak 3", "jak x"],
    ),
    s("James Bond", &["james bond", "007"]),
    s("Just Dance", &["just dance"]),
    s("Kingdom Hearts", &["kingdom hearts"]),
    s("Kirby", &["kirby", "kirbys"]),
    s("Lego", &["lego"]),
    s("Luigi's Mansion", &["luigis mansion"]),
    s("Mario", &["mario"]),
    s("Medal of Honor", &["medal of honor"]),
    s("Mega Man", &["mega man", "megaman", "rockman"]),
    s("Metal Gear", &["metal gear"]),
    s("Metal Slug", &["metal slug"]),
    s("Metroid", &["metroid"]),
    s("Monster Hunter", &["monster hunter"]),
    s("Mortal Kombat", &["mortal kombat"]),
    s("Naruto", &["naruto"]),
    s("NBA", &["nba"]),
    s("Need for Speed", &["need for speed"]),
    s("Ninja Gaiden", &["ninja gaiden", "shadow warriors"]),
    s("One Piece", &["one piece"]),
    s("Pac-Man", &["pac man", "pacman"]),
    s("Persona", &["persona"]),
    s("Pikmin", &["pikmin"]),
    s("Pokémon", &["pokemon", "pocket monsters"]),
    s("Prince of Persia", &["prince of persia"]),
    s(
        "Pro Evolution Soccer",
        &["pro evolution soccer", "winning eleven"],
    ),
    s("Professor Layton", &["layton"]),
    s("Ratchet & Clank", &["ratchet"]),
    s("Rayman", &["rayman"]),
    s("Resident Evil", &["resident evil", "biohazard"]),
    s("Ridge Racer", &["ridge racer"]),
    s("Silent Hill", &["silent hill"]),
    s(
        "Sly Cooper",
        &["sly cooper", "sly raccoon", "sly 2", "sly 3"],
    ),
    s("Sonic", &["sonic"]),
    s("SoulCalibur", &["soulcalibur", "soul calibur"]),
    s("Splinter Cell", &["splinter cell"]),
    s("Spyro", &["spyro"]),
    s(
        "Star Fox",
        &["star fox", "starfox", "starwing", "lylat wars"],
    ),
    s("Star Wars", &["star wars"]),
    s("Street Fighter", &["street fighter"]),
    s("Streets of Rage", &["streets of rage", "bare knuckle"]),
    s("Super Smash Bros.", &["smash bros"]),
    s(
        "Tales of",
        &[
            "tales of symphonia",
            "tales of phantasia",
            "tales of vesperia",
            "tales of the abyss",
            "tales of graces",
            "tales of xillia",
            "tales of zestiria",
            "tales of berseria",
            "tales of arise",
            "tales of destiny",
            "tales of eternia",
            "tales of hearts",
            "tales of legendia",
            "tales of innocence",
        ],
    ),
    s(
        "Teenage Mutant Ninja Turtles",
        &["ninja turtles", "hero turtles", "tmnt"],
    ),
    s("Tekken", &["tekken"]),
    s("Tetris", &["tetris"]),
    s("The Elder Scrolls", &["elder scrolls"]),
    s("The King of Fighters", &["king of fighters"]),
    s("The Sims", &["the sims", "les sims"]),
    s("Tomb Raider", &["tomb raider"]),
    s("Tony Hawk", &["tony hawk", "tony hawks"]),
    s("Uncharted", &["uncharted"]),
    s("Wario", &["wario", "warioware"]),
    s("Worms", &["worms"]),
    s("Yakuza", &["yakuza"]),
    s("Yoshi", &["yoshi", "yoshis"]),
    s("Yu-Gi-Oh!", &["yu gi oh", "yugioh"]),
    s("Zelda", &["zelda"]),
];

/// The terms of each series between spaces, as they are looked for: whole words only.
static WHOLE_WORDS: LazyLock<Vec<(&'static Series, Vec<String>)>> = LazyLock::new(|| {
    let between = |s: &Series| s.terms.iter().map(|t| format!(" {t} ")).collect();
    SERIES.iter().map(|s| (s, between(s))).collect()
});

/// The series a title belongs to. `Mario & Sonic` is in both.
pub(crate) fn of(title: &str) -> impl Iterator<Item = &'static Series> {
    let text = format!(" {} ", words(title).join(" "));
    WHOLE_WORDS
        .iter()
        .filter(move |(_, terms)| terms.iter().any(|t| text.contains(t)))
        .map(|(s, _)| *s)
}

/// The SQL condition of a series' games. No parameter: the terms come from the table above.
/// `sort_name` is folded already; its punctuation goes as `title::words` does.
pub(crate) fn sql(name: &str) -> String {
    let Some(series) = SERIES.iter().find(|s| s.name == name) else {
        return "0".into();
    };
    let mut col = "replace(replace(g.sort_name, '''', ''), '’', '')".to_string();
    for c in [
        '-', ':', '.', ',', '!', '?', '/', '&', '+', '_', '(', ')', '[', ']', '~', '™', '®',
    ] {
        col = format!("replace({col}, '{c}', ' ')");
    }
    let terms: Vec<String> = series
        .terms
        .iter()
        .map(|t| format!("instr(' ' || {col} || ' ', ' {t} ') > 0"))
        .collect();
    format!("({})", terms.join(" OR "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(title: &str) -> Vec<&'static str> {
        of(title).map(|s| s.name).collect()
    }

    #[test]
    fn a_title_says_its_series() {
        assert_eq!(names("New SUPER MARIO BROS. 2"), ["Mario"]);
        assert_eq!(names("Pokémon Version Émeraude"), ["Pokémon"]);
        assert_eq!(names("Yoshi's Island"), ["Yoshi"]);
        assert_eq!(
            names("Mario & Sonic at the Olympic Games"),
            ["Mario", "Sonic"]
        );
        assert_eq!(names("Marionette"), Vec::<&str>::new());
        assert_eq!(names("Dragon Age"), Vec::<&str>::new());
    }

    #[test]
    fn terms_are_written_as_titles_are_read() {
        for s in SERIES {
            for t in s.terms {
                assert_eq!(words(t).join(" "), *t, "{}", s.name);
            }
            assert!(!s.name.contains(':'));
        }
    }
}
