//! Genres written in several ways are one genre: `Plates-formes`, `Plateforme` and `Platform`
//! come from the languages and habits of the metadata sites, sometimes in the same library.

use gu_core::title::words;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Every spelling of a genre, one line per genre. A spelling is searched for inside the genre
/// texts, so none is short or common enough to be found in another word.
const GENRES: &[&[&str]] = &[
    &[
        "Plateforme",
        "Plates-formes",
        "Plate-forme",
        "Plateformes",
        "Platform",
        "Platformer",
        "Platforms",
        "Plattform",
        "Plattformer",
        "Jump'n'Run",
        "Jump and Run",
        "Jump & Run",
        "Plataformas",
        "Plataforma",
        "Piattaforme",
        "Piattaforma",
        "Platformowe",
        "Платформер",
        "アクションプラットフォーム",
        "Run & Jump",
        "Run and Jump",
    ],
    &[
        "Jeu de rôle",
        "Jeu de rôles",
        "Jeux de rôle",
        "Jeu de Rôle",
        "Jeu de role",
        "RPG",
        "Role playing game",
        "Role-playing game",
        "Role-Playing Games",
        "Role playing games",
        "Role-Playing",
        "Role playing",
        "Rollenspiel",
        "Rollenspiele",
        "Juego de rol",
        "Juegos de rol",
        "Gioco di ruolo",
        "Giochi di ruolo",
        "Fabularne",
        "Ролевая",
        "ロールプレイング",
    ],
    &[
        "Beat'em up",
        "Beat'em All",
        "Beat 'em up",
        "Beat 'em all",
        "Beat em up",
        "Beat em all",
        "Beat them all",
        "Beat them up",
        "Brawler",
    ],
    &[
        "Shoot'em up",
        "Shoot 'em up",
        "Shoot em up",
        "Shoot them up",
        "Shmup",
        "Shoot'em all",
    ],
    &[
        "Tir",
        "Jeu de tir",
        "Shooter",
        "Shooting",
        "Disparos",
        "Sparatutto",
        "Strzelanka",
        "Strzelanki",
        "Шутер",
        "シューティング",
    ],
    &[
        "Course",
        "Courses",
        "Conduite",
        "Course, Conduite",
        "Course automobile",
        "Racing",
        "Driving",
        "Race",
        "Rennspiel",
        "Rennspiele",
        "Rennen",
        "Carreras",
        "Conducción",
        "Corrida",
        "Guida",
        "Wyścigi",
        "Гонки",
        "レース",
    ],
    &[
        "Combat",
        "Combats",
        "Fighting",
        "Fighter",
        "Versus fighting",
        "Kampfspiel",
        "Kampfspiele",
        "Pelea",
        "Peleas",
        "Picchiaduro",
        "Bijatyka",
        "Bijatyki",
        "Файтинг",
        "対戦格闘",
    ],
    &[
        "Aventure",
        "Aventures",
        "Adventure",
        "Adventures",
        "Abenteuer",
        "Aventura",
        "Aventuras",
        "Avventura",
        "Przygodowe",
        "Приключения",
        "アドベンチャー",
    ],
    &[
        "Sport",
        "Sports",
        "Deportes",
        "Deporte",
        "Esportes",
        "Esporte",
        "Sportspiel",
        "Sportowe",
        "Спорт",
        "スポーツ",
    ],
    &[
        "Réflexion",
        "Reflexion",
        "Puzzle",
        "Puzzles",
        "Puzzle-Game",
        "Puzzle game",
        "Casse-tête",
        "Denkspiel",
        "Denkspiele",
        "Rompecabezas",
        "Rompicapo",
        "Quebra-cabeça",
        "Logiczne",
        "Головоломка",
        "パズル",
    ],
    &[
        "Stratégie",
        "Strategie",
        "Strategy",
        "Estrategia",
        "Estratégia",
        "Strategia",
        "Strategiczne",
        "Стратегия",
        "ストラテジー",
    ],
    &[
        "Horreur",
        "Horror",
        "Survival horror",
        "Terror",
        "Orrore",
        "Хоррор",
        "ホラー",
    ],
    &[
        "Musique",
        "Musical",
        "Rythme",
        "Musique et rythme",
        "Music",
        "Rhythm",
        "Music and rhythm",
        "Musik",
        "Rhythmus",
        "Musica",
        "Música",
        "Ritmo",
        "Музыка",
        "リズム",
    ],
    &[
        "Party game",
        "Party games",
        "Party-Game",
        "Party",
        "Partyspiel",
        "Jeu d'ambiance",
    ],
    &[
        "Jeu de société",
        "Jeu de societe",
        "Jeux de société",
        "Plateau",
        "Jeu de plateau",
        "Board game",
        "Board games",
        "Brettspiel",
        "Brettspiele",
        "Juego de mesa",
        "Juegos de mesa",
        "Gioco da tavolo",
        "Jogo de tabuleiro",
        "Tabuleiro",
    ],
    &["Flipper", "Pinball"],
    &[
        "Infiltration",
        "Stealth",
        "Sigilo",
        "Furtivo",
        "Schleichspiel",
    ],
    &[
        "Bac à sable",
        "Bac a sable",
        "Sandbox",
        "Mundo abierto",
        "Monde ouvert",
        "Open world",
    ],
    &[
        "Survie",
        "Survival",
        "Supervivencia",
        "Sopravvivenza",
        "Sobrevivência",
    ],
    &[
        "Simulation de vol",
        "Flight simulator",
        "Flight simulation",
        "Flight sim",
        "Flugsimulator",
        "Flugsimulation",
        "Simulador de vuelo",
    ],
    &[
        "Simulation de vie",
        "Life simulation",
        "Life sim",
        "Lebenssimulation",
    ],
    &[
        "Gestion",
        "Management",
        "Gestión",
        "Gestione",
        "Gestão",
        "Aufbauspiel",
    ],
    &["Labyrinthe", "Maze", "Labyrinth", "Laberinto", "Labirinto"],
    &["Occasionnel", "Casual"],
    &["Indépendant", "Indie", "Independent", "Independiente"],
    &["Rogue-like", "Roguelike", "Rogue-lite", "Roguelite"],
    &[
        "Éducatif",
        "Educatif",
        "Educational",
        "Edutainment",
        "Lernspiel",
        "Educativo",
    ],
    &["Lutte", "Catch", "Wrestling"],
    &[
        "Massivement multijoueur",
        "Massively multiplayer",
        "MMORPG",
        "Multijugador masivo",
    ],
    &["Véhicule", "Véhicules", "Vehicle", "Vehicles"],
    &[
        "Casse briques",
        "Casse-briques",
        "Breakout",
        "Brick breaker",
    ],
    &[
        "Visual novel",
        "Visual novels",
        "Roman visuel",
        "Novela visual",
    ],
];

/// Case, accents and punctuation do not make another genre, nor does a plural.
fn fold(part: &str) -> String {
    words(part)
        .iter()
        .map(|w| match w.strip_suffix('s') {
            Some(one) if one.chars().count() >= 4 => one,
            _ => w.as_str(),
        })
        .collect()
}

/// The genre of each folded spelling: folded once, not for every game of the library.
static BY_SPELLING: LazyLock<HashMap<String, &'static [&'static str]>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for g in GENRES {
        for s in *g {
            map.entry(fold(s)).or_insert(*g);
        }
    }
    map
});

fn group(part: &str) -> Option<&'static [&'static str]> {
    BY_SPELLING.get(&fold(part)).copied()
}

/// The same text for every spelling of a genre.
pub fn key(part: &str) -> String {
    group(part).map_or_else(|| fold(part), |g| fold(g[0]))
}

/// The texts to look for in a genre column to find this genre, whatever its spelling.
pub fn spellings(part: &str) -> Vec<String> {
    let mut out = vec![part.to_string()];
    for s in group(part).unwrap_or_default() {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(s)) {
            out.push(s.to_string());
        }
    }
    // One that contains another is already found by it.
    let all = out.clone();
    out.retain(|s| {
        let s = s.to_ascii_lowercase();
        !all.iter().any(|o| {
            let o = o.to_ascii_lowercase();
            o != s && s.contains(&o)
        })
    });
    out
}

/// The parts of a genre text: `Sports / Football` → `Sports`, `Football`; a genre written
/// twice (`Plateforme / Platform`) counts once.
pub fn parts(genre: &str) -> Vec<String> {
    let mut seen = Vec::new();
    genre
        .split(['/', ',', ';'])
        .map(str::trim)
        .filter(|p| p.chars().count() >= 2)
        .filter(|p| {
            let k = key(p);
            let new = !seen.contains(&k);
            seen.push(k);
            new
        })
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spelling_is_one_genre() {
        for (a, b) in [
            ("Plates-formes", "Plateforme"),
            ("Platform", "plataformas"),
            ("Jeu de Rôle", "RPG"),
            ("Beat'em All", "beat 'em up"),
            ("Shoot'em Up", "Shoot'em up"),
            ("Sports", "Sport"),
            ("Jeu de societe", "Jeu de société"),
            ("Puzzle-Game", "Réflexion"),
        ] {
            assert_eq!(key(a), key(b), "{a} = {b}");
        }
        for (a, b) in [
            ("Tir", "Shoot'em up"),
            ("Simulation de vie", "Simulation de vol"),
            ("Action", "Aventure"),
            ("Jeu de rôle", "Action RPG"),
            ("Horreur", "Survie"),
        ] {
            assert_ne!(key(a), key(b), "{a} ≠ {b}");
        }
    }

    #[test]
    fn no_spelling_belongs_to_two_genres() {
        let mut seen = std::collections::HashMap::new();
        for (i, g) in GENRES.iter().enumerate() {
            for s in *g {
                let other = seen.insert(fold(s), i);
                assert!(other.is_none_or(|o| o == i), "{s}");
            }
        }
    }

    #[test]
    fn a_genre_finds_its_other_spellings() {
        let s = spellings("Plateforme");
        assert!(s.contains(&"Plates-formes".to_string()), "{s:?}");
        assert!(!s.contains(&"Platformer".to_string()), "Platform finds it");
        assert_eq!(spellings("Skateboard"), ["Skateboard"]);
    }

    #[test]
    fn parts_split_trim_and_count_once() {
        assert_eq!(parts("Sports / Football"), ["Sports", "Football"]);
        assert_eq!(parts("Action, RPG;Puzzle"), ["Action", "RPG", "Puzzle"]);
        assert_eq!(parts("Plateforme / Platform"), ["Plateforme"]);
        assert!(parts(" / ").is_empty());
    }
}
