//! Android credential store: the plugin's Keystore commands behind `SecretBridge`.

use gu_android::GuAndroidExt;
use gu_app::credentials::{KeystoreSecrets, SecretBridge, Secrets};
use std::sync::Arc;
use tauri::{AppHandle, Runtime};

struct AndroidSecretBridge<R: Runtime>(AppHandle<R>);

impl<R: Runtime> SecretBridge for AndroidSecretBridge<R> {
    fn get(&self, entry: &str) -> Option<String> {
        match self.0.gu_android().secret_get(entry) {
            Ok(value) => value,
            Err(e) => {
                tracing::warn!("Keystore read of {entry}: {e}");
                None
            }
        }
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        self.0
            .gu_android()
            .secret_set(entry, value)
            .map_err(anyhow::Error::msg)
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        self.0
            .gu_android()
            .secret_delete(entry)
            .map_err(anyhow::Error::msg)
    }
}

/// The app's credential store on Android.
pub fn secrets<R: Runtime>(app: &AppHandle<R>) -> Arc<dyn Secrets> {
    Arc::new(KeystoreSecrets::new(Arc::new(AndroidSecretBridge(
        app.clone(),
    ))))
}
