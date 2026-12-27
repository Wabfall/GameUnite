//! Passwords, tokens and keys, in the platform's credential store: never in `settings.json` nor
//! in the log.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use gu_core::locked;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The name every entry is under.
pub const SERVICE: &str = "GameUnite";

pub trait Secrets: Send + Sync {
    fn get(&self, entry: &str) -> Option<String>;
    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, entry: &str) -> anyhow::Result<()>;

    /// The user accepted (or refused) the encrypted-file fallback; stores without one ignore
    /// it.
    fn set_file_fallback(&self, _allow: bool) {}
}

/// What the Android plugin provides: the Keystore work happens on the Kotlin side, this is the
/// bridge the app implements over the plugin handle.
pub trait SecretBridge: Send + Sync {
    fn get(&self, entry: &str) -> Option<String>;
    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, entry: &str) -> anyhow::Result<()>;
}

/// Android's credential store: an AES-GCM key in `AndroidKeyStore` behind the plugin. Built the
/// same way on every target so that a fake bridge can test it.
pub struct KeystoreSecrets(Arc<dyn SecretBridge>);

impl KeystoreSecrets {
    pub fn new(bridge: Arc<dyn SecretBridge>) -> Self {
        Self(bridge)
    }
}

impl Secrets for KeystoreSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        self.0.get(entry)
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        self.0.set(entry, value)
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        self.0.delete(entry)
    }
}

/// The platform credential manager (Windows Credential Manager, macOS Keychain, Secret Service
/// on Linux). Android uses its own Keystore implementation (A0).
#[cfg(not(target_os = "android"))]
pub struct KeyringSecrets;

#[cfg(not(target_os = "android"))]
impl Secrets for KeyringSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        keyring::Entry::new(SERVICE, entry)
            .ok()?
            .get_password()
            .ok()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        keyring::Entry::new(SERVICE, entry)?.set_password(value)?;
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        match keyring::Entry::new(SERVICE, entry)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

/// Android: `keyring` has no backend there; A0 adds the Keystore implementation of `Secrets`.
#[cfg(target_os = "android")]
pub struct KeyringSecrets;

#[cfg(target_os = "android")]
impl Secrets for KeyringSecrets {
    fn get(&self, _entry: &str) -> Option<String> {
        None
    }

    fn set(&self, _entry: &str, _value: &str) -> anyhow::Result<()> {
        anyhow::bail!("no credential store on Android yet")
    }

    fn delete(&self, _entry: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

/// A keyring that may be locked (Linux without an unlocked Secret Service) and an encrypted
/// file the user opted into. The fallback is only written when the setting allows it.
pub struct ChainSecrets {
    primary: Arc<dyn Secrets>,
    fallback: Arc<dyn Secrets>,
    allow_file_fallback: AtomicBool,
}

impl ChainSecrets {
    pub fn new(
        primary: Arc<dyn Secrets>,
        fallback: Arc<dyn Secrets>,
        allow_file_fallback: bool,
    ) -> Self {
        Self {
            primary,
            fallback,
            allow_file_fallback: AtomicBool::new(allow_file_fallback),
        }
    }

    pub fn allows_file_fallback(&self) -> bool {
        self.allow_file_fallback.load(Ordering::Relaxed)
    }
}

/// The keyring error when no Secret Service is unlocked (D-Bus name missing, no session).
fn no_secret_service(e: &anyhow::Error) -> bool {
    let text = format!("{e:#}").to_lowercase();
    text.contains("secret service")
        || text.contains("org.freedesktop.secrets")
        || text.contains("no such interface")
        || text.contains("keyring")
}

impl Secrets for ChainSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        self.primary.get(entry).or_else(|| self.fallback.get(entry))
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        match self.primary.set(entry, value) {
            Ok(()) => Ok(()),
            Err(e) if no_secret_service(&e) && self.allows_file_fallback() => {
                self.fallback.set(entry, value)
            }
            Err(e) => Err(e),
        }
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        let primary = self.primary.delete(entry);
        let fallback = self.fallback.delete(entry);
        primary?;
        fallback
    }

    fn set_file_fallback(&self, allow: bool) {
        self.allow_file_fallback.store(allow, Ordering::Relaxed);
    }
}

/// Entries in `secrets.bin` of the config folder, encrypted with ChaCha20-Poly1305. The key is
/// in `secrets.key` (mode 0600), so copying one file does not reveal the passwords.
pub struct FileSecrets {
    dir: PathBuf,
    lock: Mutex<()>,
}

const KEY_FILE: &str = "secrets.key";
const DATA_FILE: &str = "secrets.bin";
const AAD: &[u8] = b"gameunite-secrets-v1";

impl FileSecrets {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            lock: Mutex::new(()),
        }
    }

    fn key(&self) -> anyhow::Result<[u8; 32]> {
        let path = self.dir.join(KEY_FILE);
        if let Ok(text) = std::fs::read_to_string(&path) {
            let bytes = hex::decode(text.trim()).map_err(|e| anyhow::anyhow!("{path:?}: {e}"))?;
            let key: [u8; 32] = bytes
                .try_into()
                .map_err(|_| anyhow::anyhow!("{path:?}: bad key length"))?;
            return Ok(key);
        }
        std::fs::create_dir_all(&self.dir)?;
        let key = rand::random::<[u8; 32]>();
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        let mut file = options.open(&path)?;
        file.write_all(hex::encode(key).as_bytes())?;
        Ok(key)
    }

    fn read_all(&self) -> BTreeMap<String, String> {
        let Ok(bytes) = std::fs::read(self.dir.join(DATA_FILE)) else {
            return BTreeMap::new();
        };
        if bytes.len() <= 12 {
            return BTreeMap::new();
        }
        let key = match self.key() {
            Ok(k) => k,
            Err(e) => {
                tracing::warn!("secrets: {e}");
                return BTreeMap::new();
            }
        };
        let cipher = ChaCha20Poly1305::new((&key).into());
        let (nonce, body) = bytes.split_at(12);
        let plain = match cipher.decrypt(
            &Nonce::try_from(nonce).expect("split_at(12)"),
            Payload {
                msg: body,
                aad: AAD,
            },
        ) {
            Ok(p) => p,
            Err(_) => {
                tracing::warn!("secrets.bin cannot be decrypted");
                return BTreeMap::new();
            }
        };
        serde_json::from_slice(&plain).unwrap_or_default()
    }

    fn write_all(&self, map: &BTreeMap<String, String>) -> anyhow::Result<()> {
        let key = self.key()?;
        let cipher = ChaCha20Poly1305::new((&key).into());
        let nonce = rand::random::<[u8; 12]>();
        let json = serde_json::to_vec(map)?;
        let encrypted = cipher
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: &json,
                    aad: AAD,
                },
            )
            .map_err(|_| anyhow::anyhow!("encrypting the secrets"))?;
        let mut out = nonce.to_vec();
        out.extend(encrypted);
        std::fs::write(self.dir.join(DATA_FILE), out)?;
        Ok(())
    }
}

impl Secrets for FileSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        let _guard = locked(&self.lock);
        self.read_all().get(entry).cloned()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        let _guard = locked(&self.lock);
        let mut map = self.read_all();
        map.insert(entry.into(), value.into());
        self.write_all(&map)
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        let _guard = locked(&self.lock);
        let mut map = self.read_all();
        map.remove(entry);
        self.write_all(&map)
    }
}

/// The credential store to use: a keyring, with the opt-in encrypted file on Linux when the
/// keyring cannot be reached.
#[cfg(target_os = "linux")]
pub fn platform_secrets(config_dir: &Path, allow_file_fallback: bool) -> Arc<dyn Secrets> {
    Arc::new(ChainSecrets::new(
        Arc::new(KeyringSecrets),
        Arc::new(FileSecrets::new(config_dir)),
        allow_file_fallback,
    ))
}

/// macOS ties a Keychain entry to the exact build that made it, because GameUnite has no Apple
/// signature: every update would ask for the password again, at start. The tokens of paired
/// PCs (`remote-…`: they only open GameUnite on that PC, which can revoke them) are therefore
/// kept in files only the user can read. Accounts and API keys stay in the Keychain.
pub struct TokenFiles {
    inner: Arc<dyn Secrets>,
    dir: PathBuf,
}

impl TokenFiles {
    pub fn new(inner: Arc<dyn Secrets>, config_dir: &Path) -> Self {
        Self {
            inner,
            dir: config_dir.join("remote"),
        }
    }

    /// The file of a host's token; `None` for the other entries.
    fn path(&self, entry: &str) -> Option<PathBuf> {
        let id = entry.strip_prefix("remote-")?;
        let safe = !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        safe.then(|| self.dir.join(format!("{id}.token")))
    }

    fn write(&self, path: &Path, value: &str) -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(&self.dir)?;
        let tmp = path.with_extension("tmp");
        // A new file, so that the mode below applies.
        let _ = std::fs::remove_file(&tmp);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&tmp)?.write_all(value.as_bytes())?;
        std::fs::rename(&tmp, path)
    }
}

impl Secrets for TokenFiles {
    fn get(&self, entry: &str) -> Option<String> {
        let Some(path) = self.path(entry) else {
            return self.inner.get(entry);
        };
        if let Ok(token) = std::fs::read_to_string(&path) {
            return Some(token);
        }
        // Paired with an older version: asked to the Keychain once, then kept here.
        let token = self.inner.get(entry)?;
        if let Err(e) = self.write(&path, &token) {
            tracing::warn!("remote token: {e}");
        }
        Some(token)
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        match self.path(entry) {
            Some(path) => Ok(self.write(&path, value)?),
            None => self.inner.set(entry, value),
        }
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        if let Some(path) = self.path(entry) {
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        self.inner.delete(entry)
    }
}

#[cfg(target_os = "macos")]
pub fn platform_secrets(config_dir: &Path, _allow_file_fallback: bool) -> Arc<dyn Secrets> {
    Arc::new(TokenFiles::new(Arc::new(KeyringSecrets), config_dir))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn platform_secrets(_config_dir: &Path, _allow_file_fallback: bool) -> Arc<dyn Secrets> {
    Arc::new(KeyringSecrets)
}

/// For tests.
#[derive(Default)]
pub struct MemSecrets(Mutex<HashMap<String, String>>);

impl Secrets for MemSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        locked(&self.0).get(entry).cloned()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        locked(&self.0).insert(entry.into(), value.into());
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        locked(&self.0).remove(entry);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paired_hosts_token_leaves_the_keychain_for_a_private_file() {
        let tmp = tempfile::tempdir().unwrap();
        let keychain = Arc::new(MemSecrets::default());
        keychain.set("remote-abc", "old").unwrap();
        let s = TokenFiles::new(keychain.clone(), tmp.path());
        assert_eq!(s.get("remote-abc").as_deref(), Some("old"));
        keychain.delete("remote-abc").unwrap();
        assert_eq!(s.get("remote-abc").as_deref(), Some("old"), "kept here");
        s.set("remote-abc", "new").unwrap();
        assert_eq!(s.get("remote-abc").as_deref(), Some("new"));
        assert_eq!(keychain.get("remote-abc"), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = tmp.path().join("remote/abc.token");
            let mode = std::fs::metadata(file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        s.delete("remote-abc").unwrap();
        assert_eq!(s.get("remote-abc"), None);

        s.set("steam-webapi", "key").unwrap();
        assert_eq!(keychain.get("steam-webapi").as_deref(), Some("key"));
        s.set("remote-../x", "t").unwrap();
        assert_eq!(keychain.get("remote-../x").as_deref(), Some("t"));
    }

    const ENTRY: &str = "screenscraper";

    #[derive(Default)]
    struct FakeBridge {
        calls: Mutex<Vec<String>>,
        values: Mutex<HashMap<String, String>>,
    }

    impl SecretBridge for FakeBridge {
        fn get(&self, entry: &str) -> Option<String> {
            self.calls.lock().unwrap().push(format!("get:{entry}"));
            self.values.lock().unwrap().get(entry).cloned()
        }

        fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("set:{entry}={value}"));
            self.values
                .lock()
                .unwrap()
                .insert(entry.into(), value.into());
            Ok(())
        }

        fn delete(&self, entry: &str) -> anyhow::Result<()> {
            self.calls.lock().unwrap().push(format!("delete:{entry}"));
            self.values.lock().unwrap().remove(entry);
            Ok(())
        }
    }

    #[test]
    fn keystore_secrets_use_the_bridge_and_round_trip() {
        let bridge = Arc::new(FakeBridge::default());
        let s = KeystoreSecrets::new(bridge.clone());
        s.set(ENTRY, "me\nsecret").unwrap();
        assert_eq!(s.get(ENTRY).as_deref(), Some("me\nsecret"));
        s.delete(ENTRY).unwrap();
        assert!(s.get(ENTRY).is_none());
        assert_eq!(
            *bridge.calls.lock().unwrap(),
            vec![
                format!("set:{ENTRY}=me\nsecret"),
                format!("get:{ENTRY}"),
                format!("delete:{ENTRY}"),
                format!("get:{ENTRY}"),
            ]
        );
    }

    struct BrokenKeyring;

    impl Secrets for BrokenKeyring {
        fn get(&self, _entry: &str) -> Option<String> {
            None
        }
        fn set(&self, _entry: &str, _value: &str) -> anyhow::Result<()> {
            anyhow::bail!("no Secret Service: org.freedesktop.secrets is missing")
        }
        fn delete(&self, _entry: &str) -> anyhow::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_file_fallback_is_opt_in() {
        let fallback = MemSecrets::default();
        let refused = ChainSecrets::new(Arc::new(BrokenKeyring), Arc::new(fallback), false);
        let err = refused.set("steam-webapi", "KEY").unwrap_err();
        assert!(no_secret_service(&err));
        assert!(refused.get("steam-webapi").is_none());

        let accepted = ChainSecrets::new(refused.primary.clone(), refused.fallback.clone(), true);
        accepted.set("steam-webapi", "KEY").unwrap();
        assert_eq!(accepted.get("steam-webapi").as_deref(), Some("KEY"));
        assert_eq!(refused.fallback.get("steam-webapi").as_deref(), Some("KEY"));
        accepted.delete("steam-webapi").unwrap();
        assert!(accepted.get("steam-webapi").is_none());
    }

    #[test]
    fn the_file_store_encrypts_and_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let s = FileSecrets::new(tmp.path());
        s.set("steam-webapi", "S3CRET").unwrap();
        s.set("screenscraper", "user\npassword").unwrap();
        assert_eq!(
            FileSecrets::new(tmp.path()).get("steam-webapi").as_deref(),
            Some("S3CRET")
        );
        assert_eq!(
            FileSecrets::new(tmp.path()).get("screenscraper").as_deref(),
            Some("user\npassword")
        );
        let data = std::fs::read(tmp.path().join(DATA_FILE)).unwrap();
        assert!(
            !data.windows(6).any(|w| w == b"S3CRET"),
            "the value is not in clear"
        );
        assert!(tmp.path().join(KEY_FILE).is_file());

        s.delete("steam-webapi").unwrap();
        assert!(s.get("steam-webapi").is_none());
        assert_eq!(
            s.get("screenscraper").as_deref(),
            Some("user\npassword"),
            "other entries stay"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_file_store_key_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        FileSecrets::new(tmp.path()).set("a", "b").unwrap();
        let mode = std::fs::metadata(tmp.path().join(KEY_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
