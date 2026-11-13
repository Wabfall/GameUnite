//! Epic and GOG sign-in for installs (D2): the pages opened in a GameUnite window, the code
//! they give back, and the command that hands it to Legendary or gogdl. Password and tokens
//! never pass through GameUnite: the tools keep them in `config_dir/tools`.

use gu_core::AppPaths;
use gu_pcgames::Store;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Legendary's OAuth client (`legendary/api/egs.py`, `EPCAPI._user_basic`).
pub const EPIC_CLIENT_ID: &str = "34a02cf8f4414e29b15921876da36f9a";

/// The page whose JSON answer holds the Epic authorization code.
pub const EPIC_REDIRECT_PAGE: &str = "https://www.epicgames.com/id/api/redirect";

/// Where the GOG page sends the browser once signed in.
pub const GOG_REDIRECT_PAGE: &str = "https://embed.gog.com/on_login_success";

/// Heroic's GOG client id (`heroic-gogdl/gogdl/auth.py`, `CLIENT_ID`).
pub const GOG_CLIENT_ID: &str = "46899977096215655";

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Legendary's login page: it ends on [`EPIC_REDIRECT_PAGE`] with the code in its JSON body.
pub fn epic_login_url() -> String {
    let redirect = format!("{EPIC_REDIRECT_PAGE}?clientId={EPIC_CLIENT_ID}&responseType=code");
    format!(
        "https://www.epicgames.com/id/login?redirectUrl={}",
        percent_encode(&redirect)
    )
}

/// The GOG page Heroic opens in its sign-in window (`layout=galaxy` shows the same form).
pub fn gog_login_url() -> String {
    format!(
        "https://auth.gog.com/auth?client_id={GOG_CLIENT_ID}\
         &redirect_uri=https%3A%2F%2Fembed.gog.com%2Fon_login_success%3Forigin%3Dclient\
         &response_type=code&layout=galaxy"
    )
}

/// The authorization code in the redirect page's JSON answer, if it is one.
pub fn epic_code(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let code = v
        .get("authorizationCode")
        .and_then(|c| c.as_str())
        .filter(|c| !c.is_empty())
        .or_else(|| {
            v.get("redirectUrl")
                .and_then(|u| u.as_str())
                .and_then(|u| query_value(u, "code"))
        })?;
    Some(code.to_string())
}

/// The code of the URL GOG sends the browser to, only on its own redirect page.
pub fn gog_code(url: &str) -> Option<String> {
    if !url.starts_with(GOG_REDIRECT_PAGE) {
        return None;
    }
    query_value(url, "code").map(str::to_string)
}

fn query_value<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key && !v.is_empty()).then_some(v)
    })
}

/// A code typed on the phone fallback, without the spaces and dashes people add.
pub fn clean_code(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// `config_dir/tools`, outside the library database.
pub fn tools_dir(paths: &AppPaths) -> PathBuf {
    paths.config_dir.join("tools")
}

/// Legendary's config folder: `LEGENDARY_CONFIG_PATH` points the tool here.
pub fn legendary_config(paths: &AppPaths) -> PathBuf {
    tools_dir(paths).join("legendary-config")
}

/// gogdl's token file (`--auth-config-path`).
pub fn gogdl_auth_file(paths: &AppPaths) -> PathBuf {
    tools_dir(paths).join("gogdl").join("auth.json")
}

/// Legendary saves `user.json` in its config folder once signed in.
pub fn epic_connected(paths: &AppPaths) -> bool {
    legendary_config(paths).join("user.json").is_file()
}

pub fn gog_connected(paths: &AppPaths) -> bool {
    gogdl_auth_file(paths).is_file()
}

/// The tool installed by GameUnite, when it is.
pub fn tool_exe(paths: &AppPaths, id: &str) -> Option<PathBuf> {
    let ins = gu_install::installs::Installs::load(&crate::emulators::installs_path(paths));
    let i = ins.emulators.get(id)?;
    let p = paths.emulators_dir().join(id).join(&i.exe);
    p.is_file().then_some(p)
}

/// Installs Legendary or gogdl from the catalogue when it is missing.
pub fn ensure_tool(
    paths: &AppPaths,
    http: &dyn gu_http::Http,
    id: &str,
) -> anyhow::Result<PathBuf> {
    if let Some(p) = tool_exe(paths, id) {
        return Ok(p);
    }
    crate::emulators::install_tool(paths, http, id)?;
    tool_exe(paths, id).ok_or_else(|| anyhow::anyhow!("{id} is not installed"))
}

/// The command that exchanges `code` for the tool's tokens.
pub fn auth_command(store: Store, tool: &Path, code: &str, paths: &AppPaths) -> Command {
    match store {
        Store::Epic => {
            let mut c = Command::new(tool);
            c.args(["auth", "--code", code])
                .env("LEGENDARY_CONFIG_PATH", legendary_config(paths));
            c
        }
        _ => {
            let mut c = Command::new(tool);
            c.arg("--auth-config-path")
                .arg(gogdl_auth_file(paths))
                .args(["auth", "--code", code]);
            c
        }
    }
}

/// "Disconnect": Legendary deletes its user data itself; gogdl's token file goes.
pub fn disconnect(store: Store, tool: Option<&Path>, paths: &AppPaths) -> std::io::Result<()> {
    match store {
        Store::Epic => {
            if let Some(tool) = tool {
                let _ = Command::new(tool)
                    .args(["auth", "--delete"])
                    .env("LEGENDARY_CONFIG_PATH", legendary_config(paths))
                    .status();
            }
            let _ = std::fs::remove_file(legendary_config(paths).join("user.json"));
            Ok(())
        }
        _ => match std::fs::remove_file(gogdl_auth_file(paths)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epic_code_from_the_redirect_page() {
        let body = r#"{"warning":"Do not share this code","redirectUrl":"https://localhost/launcher/authorized?code=abc","authorizationCode":"0123456789abcdef0123456789abcdef","exchangeCode":null,"sid":null}"#;
        assert_eq!(
            epic_code(body).as_deref(),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(epic_code("<html>"), None);
    }

    #[test]
    fn epic_code_falls_back_to_the_redirect_url() {
        let body = r#"{"redirectUrl":"https://localhost/launcher/authorized?code=abc"}"#;
        assert_eq!(epic_code(body).as_deref(), Some("abc"));
    }

    #[test]
    fn gog_code_from_the_redirect_url() {
        let url = "https://embed.gog.com/on_login_success?origin=client&code=XYZ123";
        assert_eq!(gog_code(url).as_deref(), Some("XYZ123"));
        assert_eq!(gog_code("https://embed.gog.com/other"), None);
        assert_eq!(
            gog_code("https://evil.example/on_login_success?code=x"),
            None
        );
    }

    #[test]
    fn typed_codes_are_cleaned() {
        assert_eq!(
            clean_code("  0123 4567-89ab cdef0123456789abcdef \n").len(),
            32
        );
        assert_eq!(clean_code(" a-b c "), "abc");
    }

    #[test]
    fn tool_config_folders_are_inside_gameunite() {
        let paths = gu_core::AppPaths::in_dir(std::path::Path::new("/x"));
        assert_eq!(
            legendary_config(&paths),
            std::path::Path::new("/x/tools/legendary-config")
        );
        assert_eq!(
            gogdl_auth_file(&paths),
            std::path::Path::new("/x/tools/gogdl/auth.json")
        );
    }

    #[test]
    fn login_urls_carry_their_client() {
        let epic = epic_login_url();
        assert!(epic.starts_with("https://www.epicgames.com/id/login?redirectUrl="));
        assert!(epic.contains(EPIC_CLIENT_ID));
        assert!(!epic.contains(' '));
        let gog = gog_login_url();
        assert!(gog.starts_with("https://auth.gog.com/auth?client_id="));
        assert!(gog.contains(GOG_CLIENT_ID));
        assert!(gog.contains("redirect_uri=https%3A%2F%2Fembed.gog.com"));
    }

    #[test]
    fn auth_commands_keep_the_tools_config_in_gameunite() {
        let paths = gu_core::AppPaths::in_dir(std::path::Path::new("/x"));
        let c = auth_command(
            Store::Epic,
            std::path::Path::new("/x/legendary.exe"),
            "CODE",
            &paths,
        );
        assert_eq!(c.get_program(), std::ffi::OsStr::new("/x/legendary.exe"));
        let args: Vec<_> = c
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, ["auth", "--code", "CODE"]);
        let env: Vec<_> = c
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert!(env.iter().any(|(k, v)| k == "LEGENDARY_CONFIG_PATH"
            && v.as_deref().map(std::path::Path::new)
                == Some(std::path::Path::new("/x/tools/legendary-config"))));

        let g = auth_command(
            Store::Gog,
            std::path::Path::new("/x/gogdl.exe"),
            "CODE",
            &paths,
        );
        let args: Vec<_> = g
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args.len(), 5);
        assert_eq!(args[0], "--auth-config-path");
        assert_eq!(
            std::path::Path::new(&args[1]),
            std::path::Path::new("/x/tools/gogdl/auth.json")
        );
        assert_eq!(&args[2..], ["auth", "--code", "CODE"]);
    }

    #[test]
    fn connection_is_the_tools_own_files() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = gu_core::AppPaths::in_dir(tmp.path());
        assert!(!epic_connected(&paths) && !gog_connected(&paths));
        std::fs::create_dir_all(legendary_config(&paths)).unwrap();
        std::fs::write(legendary_config(&paths).join("user.json"), "{}").unwrap();
        assert!(epic_connected(&paths));
        std::fs::create_dir_all(gogdl_auth_file(&paths).parent().unwrap()).unwrap();
        std::fs::write(gogdl_auth_file(&paths), "{}").unwrap();
        assert!(gog_connected(&paths));
        disconnect(Store::Gog, None, &paths).unwrap();
        assert!(!gog_connected(&paths));
    }
}
