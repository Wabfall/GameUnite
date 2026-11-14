//! Android plugin: gamepad and remote input, the list of connected pads, the Keystore entries
//! and the system installer.
//!
//! The Kotlin side (`app.gameunite.android.GuAndroidPlugin`) forwards pad and remote events as
//! the same `nav` events the desktop `gu-input` thread emits, answers `padInfo`, and installs an
//! APK GameUnite downloaded (its own update).

use serde::Deserialize;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(mobile)]
mod mobile;
#[cfg(mobile)]
pub use mobile::GuAndroid;
#[cfg(not(mobile))]
mod desktop;
#[cfg(not(mobile))]
pub use desktop::GuAndroid;

/// A connected input device, as Android's `InputDevice` describes it: nothing personal.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PadInfo {
    pub name: String,
    pub vendor_id: i32,
    pub product_id: i32,
}

/// A folder chosen with `ACTION_OPEN_DOCUMENT_TREE`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafFolder {
    /// The `content://…/tree/…` URI kept in the library root.
    pub tree: String,
    /// A readable path for the settings screen.
    pub path: String,
}

/// One child document returned by the plugin's `listTree`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafEntry {
    pub name: String,
    /// The `content://…/document/…` URI of this child.
    pub document: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<i64>,
}

/// A launchable app, as the plugin's `apps` command reports it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidApp {
    pub package: String,
    pub activity: String,
    pub label: String,
    pub is_game: bool,
    /// Last update time, epoch seconds.
    pub updated_at: i64,
}

/// Which files `appIcon` wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIcons {
    pub icon: bool,
    pub banner: bool,
}

/// Access to the Android plugin from Rust code.
pub trait GuAndroidExt<R: Runtime> {
    fn gu_android(&self) -> &GuAndroid<R>;
}

impl<R: Runtime, T: Manager<R>> GuAndroidExt<R> for T {
    fn gu_android(&self) -> &GuAndroid<R> {
        self.state::<GuAndroid<R>>().inner()
    }
}

/// Initialises the plugin. On Android it registers the Kotlin plugin; on desktop it does
/// nothing (the app only depends on this crate for Android, this keeps the workspace buildable).
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("gu-android")
        .setup(|app, api| {
            #[cfg(mobile)]
            {
                let handle =
                    api.register_android_plugin("app.gameunite.android", "GuAndroidPlugin")?;
                app.manage(GuAndroid(handle));
            }
            #[cfg(not(mobile))]
            {
                let _ = api;
                app.manage(GuAndroid::<R>::default());
            }
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use gu_launcher::{Extra, Flag, IntentSpec};
    use std::collections::BTreeMap;

    /// The Kotlin `launchIntent` reads these exact camelCase keys.
    #[test]
    fn the_intent_spec_serialises_for_kotlin() {
        let spec = IntentSpec {
            package: "com.retroarch.aarch64".into(),
            activity: Some("com.retroarch.browser.retroactivity.RetroActivityFuture".into()),
            action: Some("android.intent.action.VIEW".into()),
            category: None,
            mime: Some("application/zip".into()),
            data: Some("content://roms/game.zip".into()),
            extras: BTreeMap::from([
                ("ROM".to_string(), Extra::Str("/roms/game".into())),
                ("resumeState".to_string(), Extra::Bool(false)),
                ("app_id".to_string(), Extra::Int(42)),
                (
                    "params".to_string(),
                    Extra::StrArray(vec!["-r".into(), "two".into()]),
                ),
            ]),
            flags: vec![Flag::ClearTask, Flag::ClearTop],
            grant_read: true,
        };
        let json = serde_json::to_value(&spec).unwrap();
        assert_eq!(json["package"], "com.retroarch.aarch64");
        assert_eq!(json["grantRead"], true);
        assert_eq!(json["flags"], serde_json::json!(["clearTask", "clearTop"]));
        assert_eq!(
            json["extras"]["ROM"],
            serde_json::json!({"type": "str", "value": "/roms/game"})
        );
        assert_eq!(
            json["extras"]["resumeState"],
            serde_json::json!({"type": "bool", "value": false})
        );
        assert_eq!(
            json["extras"]["app_id"],
            serde_json::json!({"type": "int", "value": 42})
        );
        assert_eq!(
            json["extras"]["params"],
            serde_json::json!({"type": "strArray", "value": ["-r", "two"]})
        );
    }

    /// The Kotlin `apps` command answers camelCase keys.
    #[test]
    fn an_android_app_deserialises_from_kotlin_json() {
        let json = serde_json::json!({
            "package": "com.example.game",
            "activity": "com.example.game.Main",
            "label": "Example",
            "isGame": true,
            "updatedAt": 1_700_000_000_i64
        });
        let app: crate::AndroidApp = serde_json::from_value(json).unwrap();
        assert_eq!(app.package, "com.example.game");
        assert!(app.is_game);
        assert_eq!(app.updated_at, 1_700_000_000);
        let icons: crate::AppIcons =
            serde_json::from_value(serde_json::json!({"icon": true, "banner": false})).unwrap();
        assert!(icons.icon && !icons.banner);
    }
}
