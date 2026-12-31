//! GameNative (`app.gamenative`): Steam and GOG games started on Android through Wine/Box64.
//! A store key (`steam:620`) becomes a `LAUNCH_GAME` intent.

use gu_launcher::{IntentCtx, IntentSpec};

pub const PACKAGE: &str = "app.gamenative";
/// Find rule of the catalog that locates GameNative.
pub const RULE: &str = "GAMENATIVE";

/// `steam:<digits>` gives `("STEAM", n)` and `gog:<digits>` `("GOG", n)`; any other key
/// (Epic app names, Ubisoft…), non-digits, zero or an overflowing number is not eligible.
pub fn source_of(key: &str) -> Option<(&'static str, i64)> {
    let (source, id) = match key.strip_prefix("steam:") {
        Some(id) => ("STEAM", id),
        None => ("GOG", key.strip_prefix("gog:")?),
    };
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = id.parse().ok()?;
    (n > 0).then_some((source, n))
}

/// The intent that starts `key` in GameNative; `component` is `package/activity` as found
/// by the `GAMENATIVE` rule.
pub fn intent(component: &str, key: &str) -> Option<IntentSpec> {
    let (source, n) = source_of(key)?;
    let template = format!(
        "%EMULATOR_GAMENATIVE% %ACTION%=app.gamenative.LAUNCH_GAME %EXTRA_game_source%={source} \
         %EXTRAINTEGER_app_id%={n}"
    );
    gu_launcher::parse_intent(
        &template,
        &IntentCtx {
            component,
            rom_path: None,
            rom_saf: "",
            rom_content: None,
        },
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_launcher::Extra;

    #[test]
    fn sources_of_store_keys() {
        assert_eq!(source_of("steam:620"), Some(("STEAM", 620)));
        assert_eq!(source_of("gog:1207658930"), Some(("GOG", 1207658930)));
        assert_eq!(source_of("epic:Sugar"), None);
        assert_eq!(source_of("ubisoft:123"), None);
        assert_eq!(source_of("steam:"), None);
        assert_eq!(source_of("steam:12a"), None);
        assert_eq!(source_of("steam:-5"), None);
        assert_eq!(source_of("steam:+5"), None);
        assert_eq!(source_of("steam:0"), None);
        assert_eq!(source_of("steam:99999999999999999999"), None);
        assert_eq!(source_of("620"), None);
    }

    #[test]
    fn the_intent_carries_source_and_id() {
        let spec = intent("app.gamenative/.MainActivity", "gog:42").unwrap();
        assert_eq!(spec.package, "app.gamenative");
        assert_eq!(
            spec.activity.as_deref(),
            Some("app.gamenative.MainActivity")
        );
        assert_eq!(spec.action.as_deref(), Some("app.gamenative.LAUNCH_GAME"));
        assert_eq!(spec.extras.len(), 2);
        assert_eq!(spec.extras["game_source"], Extra::Str("GOG".into()));
        assert_eq!(spec.extras["app_id"], Extra::Int(42));
        assert!(spec.flags.is_empty());
        assert!(intent("app.gamenative/.MainActivity", "epic:x").is_none());
    }
}
