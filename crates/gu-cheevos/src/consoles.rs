//! ES-DE system ids → RetroAchievements console ids (and the rcheevos `RC_CONSOLE_*` value,
//! which is the same number). The ids live in GameUnite's system catalog.

pub fn console_of(system: &str) -> Option<u32> {
    gu_systems::catalog()
        .get(system)?
        .ids
        .retroachievements
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_systems() {
        assert_eq!(console_of("snes"), Some(3));
        assert_eq!(console_of("psx"), Some(12));
        assert_eq!(console_of("ps2"), Some(21));
        assert_eq!(console_of("gc"), Some(16));
        assert_eq!(console_of("nds"), Some(18));
        assert_eq!(console_of("switch"), None);
    }

    #[test]
    fn ids_match_the_api() {
        let api: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../tests/fixtures/console_ids.json")).unwrap();
        for s in &gu_systems::catalog().systems {
            let Some(id) = s.ids.retroachievements else {
                continue;
            };
            assert!(
                api.iter().any(|c| c["ID"] == id),
                "{}: console id {id} unknown",
                s.id
            );
        }
    }
}
