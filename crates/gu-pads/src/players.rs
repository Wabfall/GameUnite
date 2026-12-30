//! Which pad is which player: order of connection, or the order the user chose
//! (`players.json`, a list of `guid|name` keys, player 1 first).

use crate::model::{Pad, Player};
use std::path::Path;

pub fn key(p: &Pad) -> String {
    format!("{}|{}", p.guid_raw, p.name)
}

pub fn assign(pads: &[Pad], saved: &[String]) -> Vec<Player> {
    let mut order: Vec<&Pad> = saved
        .iter()
        .filter_map(|k| pads.iter().find(|p| key(p) == *k))
        .collect();
    for p in pads {
        if !order.iter().any(|o| std::ptr::eq(*o, p)) {
            order.push(p);
        }
    }
    order
        .into_iter()
        .take(4)
        .enumerate()
        .map(|(i, p)| Player {
            n: i as u8 + 1,
            pad: p.clone(),
        })
        .collect()
}

pub fn make_first(saved: &[String], k: &str) -> Vec<String> {
    std::iter::once(k.to_string())
        .chain(saved.iter().filter(|s| *s != k).cloned())
        .collect()
}

pub fn load(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, order: &[String]) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(order).map_err(std::io::Error::other)?;
    gu_emu::apply::write_atomic(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PadType;

    fn pad(name: &str, guid: &str, index: u32) -> Pad {
        Pad {
            name: name.into(),
            guid_raw: guid.into(),
            guid_xinput: guid.into(),
            vendor: 0,
            product: 0,
            kind: PadType::Other,
            sensors: false,
            index,
            xinput_slot: None,
            apple: false,
            mapping: String::new(),
        }
    }

    #[test]
    fn saved_order_first_then_connection_order() {
        let pads = vec![pad("A", "1", 0), pad("B", "2", 1), pad("C", "3", 2)];
        let saved = vec![key(&pads[2])];
        let players = assign(&pads, &saved);
        assert_eq!(
            players
                .iter()
                .map(|p| (p.n, p.pad.name.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, "C"), (2, "A"), (3, "B")]
        );
    }

    #[test]
    fn at_most_four_players() {
        let pads: Vec<Pad> = (0..6)
            .map(|i| pad(&i.to_string(), &i.to_string(), i))
            .collect();
        assert_eq!(assign(&pads, &[]).len(), 4);
    }

    #[test]
    fn making_a_pad_player_one() {
        let saved = make_first(&["x".into(), "y".into()], "y");
        assert_eq!(saved, vec!["y".to_string(), "x".to_string()]);
    }

    #[test]
    fn saves_and_loads() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("players.json");
        save(&p, &["a|b".into()]).unwrap();
        assert_eq!(load(&p), vec!["a|b".to_string()]);
    }
}
