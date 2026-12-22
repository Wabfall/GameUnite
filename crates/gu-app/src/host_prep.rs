//! "Prepare this PC" for remote play, whichever streamer (Apollo or Sunshine) is installed.
//!
//! Four things stop another device from playing on this PC, and all of them need an
//! administrator on Windows: a streamer (Apollo is installed when none is found and the player
//! asked), the firewall rules of GameUnite, the "GameUnite" app in the streamer's `apps.json`
//! (under Program Files) and Wake-on-LAN on the wired adapters. They are done together, so the
//! player answers one administrator prompt: at install (never an install of Apollo there),
//! then from Settings › Share this PC when something changed.

use crate::apollo::{self, ApolloStatus, Located};
use crate::credentials::Secrets;
use crate::firewall::{self, FirewallState};
use crate::streamer_web::{self, WebLogin};
use std::path::{Path, PathBuf};

/// Where Apollo's installer puts it by default, and its service.
pub const APOLLO_DIR: &str = r"C:\Program Files\Apollo";
pub const APOLLO_SERVICE: &str = "ApolloService";
/// Catalogue id of Apollo's installer.
pub const APOLLO_ID: &str = "apollo";
/// The flag the administrator script runs GameUnite with to write the "GameUnite" app once the
/// streamer is there (after its install, `apps.json` did not exist yet).
pub const WRITE_APP_FLAG: &str = "--write-stream-app";

/// Apollo to install first: its installer (from the catalogue) and the web login GameUnite
/// creates for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub installer: PathBuf,
    pub login: WebLogin,
}

/// What is left to do on this PC.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub install: Option<Install>,
    pub firewall: bool,
    /// The streamer whose "GameUnite" app is missing or stale.
    pub apps: Option<Located>,
    pub wake: bool,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.install.is_none() && !self.firewall && self.apps.is_none() && !self.wake
    }
}

/// Apollo as its installer leaves it.
pub fn fresh_apollo() -> Located {
    Located {
        name: "Apollo".into(),
        apps: Path::new(APOLLO_DIR).join("config").join("apps.json"),
        service: Some(APOLLO_SERVICE.into()),
        admin: true,
    }
}

/// `force`: the player asked (a button), so the firewall rules and Wake-on-LAN are written
/// again even when they look fine. Otherwise (the installer) only what is missing, and
/// Wake-on-LAN only along with something else, so that an update asks nothing. `install`:
/// Apollo to install (Windows, none found, the player asked).
pub fn plan_for(
    windows: bool,
    firewall: Option<FirewallState>,
    streamer: Option<Located>,
    install: Option<Install>,
    force: bool,
) -> Plan {
    let fresh = install.is_some();
    let firewall = windows
        && (fresh
            || match firewall {
                Some(FirewallState::Open) => force,
                Some(_) => true,
                None => force,
            });
    let apps = if fresh {
        Some(fresh_apollo())
    } else {
        streamer
    };
    let wake = windows && (force || firewall || apps.is_some());
    Plan {
        install,
        firewall,
        apps,
        wake,
    }
}

/// The streamer when its "GameUnite" app is missing or stale.
fn streamer_change(exe: &Path, icon: Option<&Path>) -> Option<Located> {
    let loc = apollo::locate()?;
    let text = std::fs::read_to_string(&loc.apps).ok()?;
    apollo::ensure_app_with_icon(&text, exe, icon)?;
    Some(loc)
}

/// `apps.json` of a streamer that has not written its own yet.
const EMPTY_APPS: &str = r#"{"env": {}, "apps": []}"#;

/// Writes the "GameUnite" app into the streamer's `apps.json` (as administrator on Windows:
/// [`WRITE_APP_FLAG`]). `Ok(false)`: it was already there.
pub fn write_stream_app(exe: &Path, icon: Option<&Path>) -> anyhow::Result<bool> {
    use anyhow::Context;
    let loc = apollo::locate().ok_or_else(|| anyhow::anyhow!("no Sunshine or Apollo found"))?;
    let text = std::fs::read_to_string(&loc.apps).unwrap_or_else(|_| EMPTY_APPS.into());
    let Some(next) = apollo::ensure_app_with_icon(&text, exe, icon) else {
        return Ok(false);
    };
    if let Some(dir) = loc.apps.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&loc.apps, next).with_context(|| format!("writing {}", loc.apps.display()))?;
    Ok(true)
}

fn ps_quote(text: &str) -> String {
    text.replace('\'', "''")
}

/// Wake-on-LAN on every wired adapter: the adapter's own setting, then Windows' permission to
/// wake the PC. Settings already on are left alone (changing one restarts the adapter).
pub fn wake_script() -> &'static str {
    "try { Get-NetAdapter -Physical -ErrorAction Stop | Where-Object { $_.MediaType -eq '802.3' } | \
       ForEach-Object { \
         $pm = Get-NetAdapterPowerManagement -Name $_.Name -ErrorAction SilentlyContinue; \
         if ($pm -and $pm.WakeOnMagicPacket -ne 'Enabled' -and $pm.WakeOnMagicPacket -ne 'Unsupported') { \
           Set-NetAdapterPowerManagement -Name $_.Name -WakeOnMagicPacket Enabled -ErrorAction SilentlyContinue }; \
         $ap = Get-NetAdapterAdvancedProperty -Name $_.Name -RegistryKeyword '*WakeOnMagicPacket' -ErrorAction SilentlyContinue; \
         if ($ap -and \"$($ap.RegistryValue)\" -ne '1') { \
           Set-NetAdapterAdvancedProperty -Name $_.Name -RegistryKeyword '*WakeOnMagicPacket' -RegistryValue 1 -ErrorAction SilentlyContinue }; \
         & powercfg /deviceenablewake \"$($_.InterfaceDescription)\" 2>$null | Out-Null \
       } } catch { }"
}

/// Runs a program hidden, waits for it and fails the script on a non-zero exit code
/// (PowerShell would not wait for a windowed program started with `&`).
fn run_step(program: &str, args: &[String], what: &str) -> String {
    let list = args
        .iter()
        .map(|a| format!("'{}'", ps_quote(a)))
        .collect::<Vec<_>>()
        .join(",");
    let list = if list.is_empty() {
        String::new()
    } else {
        format!(" -ArgumentList {list}")
    };
    format!(
        "$s = Start-Process -FilePath '{}'{list} -Wait -PassThru -WindowStyle Hidden; \
         if ($s.ExitCode -ne 0) {{ throw '{} failed' }}",
        ps_quote(program),
        ps_quote(what)
    )
}

/// One PowerShell script, run as administrator, doing the whole plan: Apollo's silent install
/// and login, the firewall, Wake-on-LAN, then GameUnite itself writing its app while the
/// streamer is stopped (it reads `apps.json` and the login when it starts).
pub fn script(exe: &Path, icon: Option<&Path>, plan: &Plan) -> String {
    let mut parts = vec!["$ErrorActionPreference='Stop'".to_string()];
    if let Some(install) = &plan.install {
        parts.push(run_step(
            &install.installer.to_string_lossy(),
            &["/S".to_string()],
            "Apollo's installer",
        ));
        parts.push(run_step(
            &Path::new(APOLLO_DIR).join("sunshine.exe").to_string_lossy(),
            &[
                "--creds".to_string(),
                install.login.user.clone(),
                install.login.password.clone(),
            ],
            "Apollo's login",
        ));
    }
    if plan.firewall {
        parts.push(firewall::script(exe));
    }
    if plan.wake {
        parts.push(wake_script().to_string());
    }
    if let Some(loc) = &plan.apps {
        let mut args = vec![WRITE_APP_FLAG.to_string()];
        if let Some(icon) = icon {
            args.push("--icon".into());
            args.push(icon.to_string_lossy().into_owned());
        }
        let write = run_step(&exe.to_string_lossy(), &args, "Writing the GameUnite app");
        parts.push(match &loc.service {
            Some(s) => format!(
                "try {{ Stop-Service -Name '{s}' -ErrorAction SilentlyContinue; \
                 Start-Sleep -Milliseconds 500; {write} }} \
                 finally {{ Start-Service -Name '{s}' -ErrorAction SilentlyContinue }}",
                s = ps_quote(s)
            ),
            None => write,
        });
    }
    parts.join("; ")
}

#[cfg(windows)]
fn run_elevated(script: &str) -> anyhow::Result<()> {
    use anyhow::{bail, Context};
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    let utf16: Vec<u8> = script
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    // The outer PowerShell runs as the player and starts the inner one through the
    // administrator prompt; a refused prompt throws, so both end with a failure code.
    let outer = format!(
        "$p = Start-Process -FilePath powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden \
         -ArgumentList '-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-EncodedCommand','{encoded}'; \
         exit $p.ExitCode"
    );
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &outer]);
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let status = c
        .status()
        .context("starting PowerShell for the administrator prompt")?;
    if !status.success() {
        bail!("this PC was not prepared: the administrator prompt was refused or a change failed");
    }
    Ok(())
}

/// Linux and macOS: Sunshine's folder belongs to the player, nothing needs an administrator.
#[cfg(not(windows))]
fn apply_directly(exe: &Path, icon: Option<&Path>, plan: &Plan) -> anyhow::Result<()> {
    if plan.apps.is_some() {
        write_stream_app(exe, icon)?;
        // Sunshine reads its apps when it starts; a user service is restarted when there is one.
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("systemctl")
            .args([
                "--user",
                "try-restart",
                "sunshine",
                "app-dev.lizardbyte.app.Sunshine",
            ])
            .status();
    }
    Ok(())
}

/// What [`prepare`] needs besides the program: where tools go, the network, the credential
/// store. `install_streamer`: Apollo may be installed when no streamer is found (Windows).
pub struct Host<'a> {
    pub paths: &'a gu_core::AppPaths,
    pub http: &'a dyn gu_http::Http,
    pub secrets: &'a dyn Secrets,
    pub install_streamer: bool,
}

/// Apollo's installer, downloaded when this PC has no streamer and the player asked.
fn install_for(host: &Host<'_>) -> anyhow::Result<Option<Install>> {
    if !cfg!(windows) || !host.install_streamer || apollo::locate().is_some() {
        return Ok(None);
    }
    let installer = crate::store_auth::ensure_tool(host.paths, host.http, APOLLO_ID)?;
    Ok(Some(Install {
        installer,
        login: streamer_web::new_login(),
    }))
}

/// Does what is left (see [`plan_for`] for `force`) and returns the new status.
pub fn prepare(
    host: &Host<'_>,
    exe: &Path,
    icon: Option<&Path>,
    force: bool,
) -> anyhow::Result<ApolloStatus> {
    let install = install_for(host)?;
    let plan = plan_for(
        cfg!(windows),
        firewall::state(exe),
        streamer_change(exe, icon),
        install,
        force,
    );
    if plan.is_empty() {
        return Ok(apollo::status_for(exe));
    }
    tracing::info!(
        "preparing this PC: install Apollo {}, firewall {}, streamer app {}, Wake-on-LAN {}",
        plan.install.is_some(),
        plan.firewall,
        plan.apps.as_ref().map(|l| l.name.as_str()).unwrap_or("-"),
        plan.wake
    );
    #[cfg(windows)]
    run_elevated(&script(exe, icon, &plan))?;
    #[cfg(not(windows))]
    apply_directly(exe, icon, &plan)?;
    if let Some(install) = &plan.install {
        streamer_web::save(host.secrets, &install.login)?;
    }
    Ok(apollo::status_for(exe))
}

/// Where the streamer's tile icon is kept: `<config>/remote/gameunite.png`, written once.
///
/// The streamer computes the app's number from this image and Moonlight keeps that number: a
/// new icon in a later version of GameUnite must not replace it, or no device could start a
/// stream any more.
pub fn icon_in(config_dir: &Path) -> Option<PathBuf> {
    let dir = config_dir.join("remote");
    std::fs::create_dir_all(&dir).ok()?;
    let icon = dir.join("gameunite.png");
    let there = std::fs::metadata(&icon).is_ok_and(|m| m.is_file() && m.len() > 0);
    if !there {
        std::fs::write(&icon, apollo::GAMEUNITE_ICON).ok()?;
    }
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn located() -> Located {
        Located {
            name: "Sunshine".into(),
            apps: PathBuf::from(r"C:\Program Files\Sunshine\config\apps.json"),
            service: Some("SunshineService".into()),
            admin: true,
        }
    }

    #[test]
    fn the_icon_the_streamer_knows_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let icon = icon_in(dir.path()).unwrap();
        assert_eq!(std::fs::read(&icon).unwrap(), apollo::GAMEUNITE_ICON);
        std::fs::write(&icon, b"icon of an older GameUnite").unwrap();
        assert_eq!(icon_in(dir.path()).unwrap(), icon);
        assert_eq!(std::fs::read(&icon).unwrap(), b"icon of an older GameUnite");
        std::fs::write(&icon, b"").unwrap();
        icon_in(dir.path()).unwrap();
        assert_eq!(std::fs::read(&icon).unwrap(), apollo::GAMEUNITE_ICON);
    }

    #[test]
    fn the_installer_asks_only_when_something_is_missing() {
        let open = Some(FirewallState::Open);
        assert!(
            plan_for(true, open, None, None, false).is_empty(),
            "an update asks nothing"
        );
        let blocked = plan_for(true, Some(FirewallState::Blocked), None, None, false);
        assert!(blocked.firewall && blocked.wake && blocked.apps.is_none());
        let missing = plan_for(true, Some(FirewallState::Missing), None, None, false);
        assert!(missing.firewall);
        let app = plan_for(true, open, Some(located()), None, false);
        assert!(!app.firewall && app.wake && app.apps.is_some());
        assert!(
            plan_for(true, None, None, None, false).is_empty(),
            "unreadable rules: no prompt"
        );
    }

    #[test]
    fn the_button_redoes_the_firewall_and_wake_on_lan() {
        let p = plan_for(true, Some(FirewallState::Open), None, None, true);
        assert!(p.firewall && p.wake);
    }

    #[test]
    fn linux_and_macos_only_write_the_streamer_app() {
        let p = plan_for(false, None, Some(located()), None, true);
        assert!(!p.firewall && !p.wake && p.apps.is_some());
        assert!(plan_for(false, None, None, None, true).is_empty());
    }

    fn install() -> Install {
        Install {
            installer: PathBuf::from(r"C:\GU\emulators\apollo\apollo-setup.exe"),
            login: WebLogin {
                user: "gameunite".into(),
                password: "Pw23abc".into(),
            },
        }
    }

    #[test]
    fn installing_apollo_does_everything_else_too() {
        let p = plan_for(
            true,
            Some(FirewallState::Open),
            None,
            Some(install()),
            false,
        );
        assert!(p.firewall && p.wake);
        assert_eq!(p.apps, Some(fresh_apollo()));
        assert_eq!(
            fresh_apollo().apps,
            PathBuf::from(r"C:\Program Files\Apollo")
                .join("config")
                .join("apps.json")
        );
    }

    #[test]
    fn one_script_installs_then_opens_then_writes_the_app() {
        let exe = Path::new(r"C:\Users\P\AppData\Local\GameUnite\gameunite.exe");
        let icon = Path::new(r"C:\Users\P\AppData\Roaming\GameUnite\remote\gameunite.png");
        let plan = plan_for(
            true,
            Some(FirewallState::Missing),
            None,
            Some(install()),
            true,
        );
        let s = script(exe, Some(icon), &plan);
        assert!(s.starts_with("$ErrorActionPreference='Stop'"));
        let setup = s
            .find(r"Start-Process -FilePath 'C:\GU\emulators\apollo\apollo-setup.exe' -ArgumentList '/S' -Wait")
            .unwrap();
        let creds = s
            .find("-ArgumentList '--creds','gameunite','Pw23abc'")
            .unwrap();
        let fw = s.find("New-NetFirewallRule").unwrap();
        let wake = s.find("WakeOnMagicPacket").unwrap();
        let write = s
            .find(r"-ArgumentList '--write-stream-app','--icon','C:\Users\P\AppData\Roaming\GameUnite\remote\gameunite.png'")
            .unwrap();
        assert!(setup < creds && creds < fw && fw < wake && wake < write);
        assert!(
            s.contains(r"Start-Process -FilePath 'C:\Program Files\Apollo")
                && s.contains("sunshine.exe'")
        );
        assert!(s.contains("Stop-Service -Name 'ApolloService'"));
        assert!(s.contains("finally { Start-Service -Name 'ApolloService'"));
        assert!(s.contains("if ($s.ExitCode -ne 0) { throw 'Apollo''s installer failed' }"));

        let only_wake = script(
            exe,
            None,
            &Plan {
                wake: true,
                ..Plan::default()
            },
        );
        assert!(!only_wake.contains("NetFirewallRule") && !only_wake.contains(WRITE_APP_FLAG));
    }

    #[test]
    fn the_app_is_written_into_an_existing_streamer_only() {
        let s = script(
            Path::new(r"C:\gu.exe"),
            None,
            &Plan {
                apps: Some(located()),
                ..Plan::default()
            },
        );
        assert!(!s.contains("/S") && !s.contains("--creds"));
        assert!(s.contains("Stop-Service -Name 'SunshineService'"));
        assert!(s.contains("-ArgumentList '--write-stream-app' -Wait"));
    }
}
