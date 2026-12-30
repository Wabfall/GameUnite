//! ScummVM (`scummvm.ini`, `[scummvm]`): the old 320 × 200 games in the shape they were drawn for
//! (4:3), as large as the screen allows.

use super::{set, QualityCtx};
use gu_emu::{Intent, Value};

pub fn intents(_: &QualityCtx) -> Vec<Intent> {
    let main =
        |key: &str, value: &str, why: &str| set("main", &["scummvm", key], Value::str(value), why);
    vec![
        main("aspect_ratio", "true", "proportions d'origine"),
        main("gfx_mode", "opengl", "carte graphique"),
        main("stretch_mode", "fit", "plein écran sans déformer"),
        main("vsync", "true", "synchronisation verticale"),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::tier::Tier;

    #[test]
    fn games_fill_the_screen_in_their_own_shape() {
        let (_d, det) = det("scummvm.exe", &["scummvm.ini"]);
        let i = intents(&ctx_for(&det, "scummvm", 1080, Tier::High));
        assert_eq!(
            value(&i, &["scummvm", "aspect_ratio"]).as_deref(),
            Some("true")
        );
        assert_eq!(
            value(&i, &["scummvm", "stretch_mode"]).as_deref(),
            Some("fit")
        );
    }
}
