//! ScreenScraper accounts in the platform credential manager (spec §12): never in
//! `settings.json` nor in the log. Entries `GameUnite` / `screenscraper` (the user's account)
//! and `GameUnite` / `screenscraper-dev` (GameUnite's developer account, unless built in).

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
pub use gu_scraper::screenscraper::Credentials;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const SERVICE: &str = "GameUnite";
pub const USER_ENTRY: &str = "screenscraper";
pub const DEV_ENTRY: &str = "screenscraper-dev";
/// User name and web API key.
pub const RA_ENTRY: &str = "retroachievements";
/// User name, token and Unix seconds of the login.
pub const RA_TOKEN_ENTRY: &str = "retroachievements-token";
/// Steam Web API key (https://steamcommunity.com/dev/apikey). Not a password: it only reads
/// public data, but it is personal, so it lives here and never in the settings or the log.
pub const STEAM_KEY_ENTRY: &str = "steam-webapi";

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
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.read_all().get(entry).cloned()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut map = self.read_all();
        map.insert(entry.into(), value.into());
        self.write_all(&map)
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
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
        self.0.lock().unwrap().get(entry).cloned()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().insert(entry.into(), value.into());
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().remove(entry);
        Ok(())
    }
}

fn split(v: String) -> Option<Credentials> {
    let (id, password) = v.split_once('\n')?;
    (!id.is_empty()).then(|| Credentials {
        id: id.into(),
        password: password.into(),
    })
}

fn store(s: &dyn Secrets, entry: &str, id: &str, password: &str) -> anyhow::Result<()> {
    if id.trim().is_empty() {
        s.delete(entry)
    } else {
        s.set(entry, &format!("{}\n{password}", id.trim()))
    }
}

pub fn user(s: &dyn Secrets) -> Option<Credentials> {
    s.get(USER_ENTRY).and_then(split)
}

/// An empty login forgets the account.
pub fn set_user(s: &dyn Secrets, id: &str, password: &str) -> anyhow::Result<()> {
    store(s, USER_ENTRY, id, password)
}

/// Built in at compile time (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`), else the credential manager.
pub fn dev(s: &dyn Secrets) -> Option<Credentials> {
    match (option_env!("GU_SS_DEVID"), option_env!("GU_SS_DEVPASSWORD")) {
        (Some(id), Some(pw)) if !id.is_empty() => Some(Credentials {
            id: id.into(),
            password: pw.into(),
        }),
        _ => s.get(DEV_ENTRY).and_then(split),
    }
}

pub fn set_dev(s: &dyn Secrets, id: &str, password: &str) -> anyhow::Result<()> {
    store(s, DEV_ENTRY, id, password)
}

fn split_account(v: String) -> Option<(String, String)> {
    let (user, key) = v.split_once('\n')?;
    (!user.is_empty()).then(|| (user.into(), key.into()))
}

/// The RetroAchievements account: user name and web API key.
pub fn get_ra_account(s: &dyn Secrets) -> Option<(String, String)> {
    s.get(RA_ENTRY).and_then(split_account)
}

/// An empty user name forgets the account.
pub fn set_ra_account(s: &dyn Secrets, user: &str, key: &str) -> anyhow::Result<()> {
    let user = user.trim();
    if user.is_empty() {
        s.delete(RA_ENTRY)
    } else {
        s.set(RA_ENTRY, &format!("{user}\n{}", key.trim()))
    }
}

fn split_token(v: String) -> Option<(String, String, i64)> {
    let mut parts = v.splitn(3, '\n');
    let user = parts.next()?;
    let token = parts.next()?;
    let at = parts.next()?.parse().ok()?;
    (!user.is_empty()).then(|| (user.into(), token.into(), at))
}

/// The emulators' login: user name, token and Unix seconds of the login.
pub fn get_ra_token(s: &dyn Secrets) -> Option<(String, String, i64)> {
    s.get(RA_TOKEN_ENTRY).and_then(split_token)
}

pub fn set_ra_token(s: &dyn Secrets, user: &str, token: &str, login_at: i64) -> anyhow::Result<()> {
    let user = user.trim();
    if user.is_empty() {
        s.delete(RA_TOKEN_ENTRY)
    } else {
        s.set(RA_TOKEN_ENTRY, &format!("{user}\n{token}\n{login_at}"))
    }
}

/// Forgets both entries.
pub fn clear_ra(s: &dyn Secrets) -> anyhow::Result<()> {
    s.delete(RA_ENTRY)?;
    s.delete(RA_TOKEN_ENTRY)
}

pub fn steam_key(s: &dyn Secrets) -> Option<String> {
    s.get(STEAM_KEY_ENTRY).filter(|k| !k.is_empty())
}

/// An empty key forgets it.
pub fn set_steam_key(s: &dyn Secrets, key: &str) -> anyhow::Result<()> {
    let key = key.trim();
    if key.is_empty() {
        s.delete(STEAM_KEY_ENTRY)
    } else {
        s.set(STEAM_KEY_ENTRY, key)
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
        s.set(USER_ENTRY, "me\nsecret").unwrap();
        assert_eq!(s.get(USER_ENTRY).as_deref(), Some("me\nsecret"));
        s.delete(USER_ENTRY).unwrap();
        assert!(s.get(USER_ENTRY).is_none());
        assert_eq!(
            *bridge.calls.lock().unwrap(),
            vec![
                format!("set:{USER_ENTRY}=me\nsecret"),
                format!("get:{USER_ENTRY}"),
                format!("delete:{USER_ENTRY}"),
                format!("get:{USER_ENTRY}"),
            ]
        );
    }

    #[test]
    fn user_and_developer_accounts() {
        let s = MemSecrets::default();
        assert!(user(&s).is_none());
        set_user(&s, " me ", "pa ss").unwrap();
        assert_eq!(
            user(&s),
            Some(Credentials {
                id: "me".into(),
                password: "pa ss".into()
            })
        );
        set_user(&s, "", "").unwrap();
        assert!(user(&s).is_none(), "an empty login forgets the account");
        if option_env!("GU_SS_DEVID").is_none() {
            assert!(dev(&s).is_none());
            set_dev(&s, "dev", "devpw").unwrap();
            assert_eq!(dev(&s).unwrap().id, "dev");
        }
    }

    #[test]
    fn retroachievements_account_and_token() {
        let s = MemSecrets::default();
        assert!(get_ra_account(&s).is_none() && get_ra_token(&s).is_none());
        set_ra_account(&s, " me ", "key").unwrap();
        assert_eq!(get_ra_account(&s), Some(("me".into(), "key".into())));
        set_ra_token(&s, "me", "tok", 1234).unwrap();
        assert_eq!(get_ra_token(&s), Some(("me".into(), "tok".into(), 1234)));
        clear_ra(&s).unwrap();
        assert!(get_ra_account(&s).is_none() && get_ra_token(&s).is_none());
    }

    #[test]
    fn an_empty_retroachievements_user_forgets_each_entry() {
        let s = MemSecrets::default();
        set_ra_account(&s, "me", "key").unwrap();
        set_ra_account(&s, "", "").unwrap();
        assert!(get_ra_account(&s).is_none());
        set_ra_token(&s, "me", "tok", 1).unwrap();
        set_ra_token(&s, "", "", 0).unwrap();
        assert!(get_ra_token(&s).is_none());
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

    #[test]
    fn steam_web_api_key() {
        let s = MemSecrets::default();
        assert!(steam_key(&s).is_none());
        set_steam_key(&s, " ABCDEF0123456789ABCDEF0123456789 ").unwrap();
        assert_eq!(
            steam_key(&s).as_deref(),
            Some("ABCDEF0123456789ABCDEF0123456789")
        );
        set_steam_key(&s, "").unwrap();
        assert!(steam_key(&s).is_none());
    }
}
