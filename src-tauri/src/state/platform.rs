//! What the platform gives: credentials, network, files, and Android's own services.

use super::*;
use anyhow::anyhow;
use gu_app::android::IntentHost;
use gu_app::credentials::Secrets;
use gu_app::settings::Settings;
use gu_core::Storage;
use gu_install::android::AndroidInstallHost;
use gu_launcher::{HostEnv, RealEnv};
use gu_scraper::http::Http;
use std::sync::Arc;

impl AppState {
    /// The platform credential store (or the test store).
    pub fn secrets(&self) -> &dyn Secrets {
        self.platform.secrets.as_ref()
    }

    /// Android: package visibility for `androidpackage` find rules.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_host_env(&self, env: Arc<dyn HostEnv>) {
        *locked(&self.platform.host_env) = Some(env);
    }

    /// Android: how it sees the network towards a paired host.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_network_look(&self, look: gu_app::network::Look) {
        *locked(&self.platform.network_look) = Some(look);
    }

    /// The networks where the paired hosts answered.
    pub fn networks(&self) -> gu_app::network::Networks {
        let dir = self.paths.config_dir.join("remote");
        match locked(&self.platform.network_look).clone() {
            Some(look) => gu_app::network::Networks::new(&dir, look),
            None => gu_app::network::Networks::of_this_computer(&dir),
        }
    }

    /// Android: the plugin that lists the installed apps.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_android_apps_source(&self, source: AppsSource) {
        *locked(&self.platform.apps) = Some(source);
    }

    /// Android: the plugin that starts intents and reads usage stats.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_intent_host(&self, host: Arc<dyn IntentHost>) {
        *locked(&self.platform.intent_host) = Some(host);
    }

    /// Android: the system installer and the store pages.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_android_install_host(&self, host: Arc<dyn AndroidInstallHost>) {
        *locked(&self.platform.install_host) = Some(host);
    }

    pub(super) fn android_install_host(&self) -> Option<Arc<dyn AndroidInstallHost>> {
        locked(&self.platform.install_host).clone()
    }

    /// Android: reads ROM folders through the Storage Access Framework.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_storage(&self, storage: Arc<dyn Storage>) {
        *locked(&self.platform.storage) = storage;
        *locked(&self.sources) = None;
    }

    pub fn storage(&self) -> Arc<dyn Storage> {
        locked(&self.platform.storage).clone()
    }

    pub(crate) fn host_env(&self) -> Arc<dyn HostEnv> {
        locked(&self.platform.host_env)
            .clone()
            .unwrap_or_else(|| Arc::new(RealEnv))
    }

    /// The app came back to the front: an emulator started by an intent has ended.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn on_app_resumed(&self) {
        let intent = locked(&self.playing.active)
            .as_ref()
            .and_then(|active| active.intent.clone());
        if let Some(intent) = intent {
            intent.resume();
        }
    }

    /// Android: the installed apps the import lists (empty elsewhere or when the setting is off).
    pub(super) fn android_app_entries(
        &self,
        settings: &Settings,
    ) -> Vec<gu_app::android_apps::AppEntry> {
        if !cfg!(target_os = "android")
            || !(settings.android_apps.games || settings.android_apps.all_apps)
        {
            return Vec::new();
        }
        let Some(source) = locked(&self.platform.apps).clone() else {
            return Vec::new();
        };
        let entries = source(&self.paths.media_dir());
        let emulators = gu_app::android_apps::emulator_packages(&self.sources().rules);
        gu_app::android_apps::select(&entries, &settings.android_apps, &emulators, OWN_PACKAGE)
    }

    /// Replaces the credential store (Android's Keystore bridge, known once the plugin is up).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_secrets(&self, s: Arc<dyn Secrets>) {
        self.platform.secrets.replace(s);
    }

    #[cfg(test)]
    pub fn set_http(&self, h: Arc<dyn Http>) {
        *locked(&self.platform.http) = Some(h);
    }

    pub(crate) fn http(&self) -> anyhow::Result<Arc<dyn Http>> {
        let mut h = locked(&self.platform.http);
        if h.is_none() {
            *h =
                Some(new_http_client().ok_or_else(|| anyhow!("could not create the HTTP client"))?);
        }
        Ok(h.clone().expect("set"))
    }
}
