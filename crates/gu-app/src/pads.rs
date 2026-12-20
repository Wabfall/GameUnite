//! The pads domain before a launch: pads seen now, player order, adapters.

use crate::prepare::{IntentSource, PrepareCtx};
use gu_emu::{Domain, Intent};
use gu_pads::adapters::{intents, PadCtx};
use gu_pads::players::{assign, load};
use gu_pads::sdl::PadSource;
use std::path::PathBuf;
use std::sync::Arc;

pub struct PadsSource {
    pub pads: Arc<dyn PadSource>,
    pub players_file: PathBuf,
    pub hotkeys: gu_pads::Hotkeys,
}

impl IntentSource for PadsSource {
    fn domain(&self) -> Domain {
        Domain::Pads
    }

    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
        let mut pads = self.pads.pads();
        for p in &mut pads {
            p.apple = gu_input::apple_decodes(p.vendor, p.product);
        }
        let players = assign(&pads, &load(&self.players_file));
        Ok(intents(&PadCtx {
            players: &players,
            hotkeys: &self.hotkeys,
            system: ctx.system,
            det: ctx.emulator,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoPads;
    impl PadSource for NoPads {
        fn pads(&self) -> Vec<gu_pads::Pad> {
            Vec::new()
        }
    }

    #[test]
    fn no_pad_no_intent() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("pcsx2-qt.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(t.path().join("portable.ini"), b"").unwrap();
        let det = gu_emu::detect(&exe, &gu_emu::RealDirs).unwrap();
        let s = PadsSource {
            pads: Arc::new(NoPads),
            players_file: t.path().join("p.json"),
            hotkeys: Default::default(),
        };
        let ctx = PrepareCtx {
            emulator: &det,
            system: "ps2",
            game_path: std::path::Path::new("g"),
            game_id: 1,
        };
        assert!(s.intents(&ctx).unwrap().is_empty());
    }
}
