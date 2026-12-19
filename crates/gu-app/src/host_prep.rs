//! "Prepare this PC" for remote play, whichever streamer (Apollo or Sunshine) is installed.
//!
//! Three things stop another device from playing on this PC, and all of them need an
//! administrator on Windows: the firewall rules of GameUnite, the "GameUnite" app in the
//! streamer's `apps.json` (under Program Files) and Wake-on-LAN on the wired adapters. They are
//! done together, so the player answers one administrator prompt: at install, then from
//! Settings › Remote play when something changed (a streamer installed later, for example).

use crate::apollo::{self, ApolloStatus, Located};
use crate::firewall::{self, FirewallState};
use std::path::{Path, PathBuf};

/// What is left to do on this PC.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub firewall: bool,
    /// The streamer and the `apps.json` text to write.
    pub apps: Option<(Located, String)>,
    pub wake: bool,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        !self.firewall && self.apps.is_none() && !self.wake
    }
}

/// `force`: the player asked (a button), so the firewall rules and Wake-on-LAN are written
/// again even when they look fine. Otherwise (the installer) only what is missing, and
/// Wake-on-LAN only along with something else, so that an update asks nothing.
pub fn plan_for(
    windows: bool,
    firewall: Option<FirewallState>,
    streamer: Option<(Located, String)>,
    force: bool,
) -> Plan {
    let firewall = windows
        && match firewall {
            Some(FirewallState::Open) => force,
            Some(_) => true,
            None => force,
        };
    let wake = windows && (force || firewall || streamer.is_some());
    Plan {
        firewall,
        apps: streamer,
        wake,
    }
}

/// The streamer and its new `apps.json` when the "GameUnite" app is missing or stale.
fn streamer_change(exe: &Path, icon: Option<&Path>) -> Option<(Located, String)> {
    let loc = apollo::locate()?;
    let text = std::fs::read_to_string(&loc.apps).ok()?;
    let next = apollo::ensure_app_with_icon(&text, exe, icon)?;
    Some((loc, next))
}

pub fn plan(exe: &Path, icon: Option<&Path>, force: bool) -> Plan {
    plan_for(
        cfg!(windows),
        firewall::state(exe),
        streamer_change(exe, icon),
        force,
    )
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

/// One PowerShell script, run as administrator, doing the whole plan. `apps_tmp`: where the
/// new `apps.json` was written by this (non-administrator) process.
pub fn script(exe: &Path, plan: &Plan, apps_tmp: Option<&Path>) -> String {
    let mut parts = vec!["$ErrorActionPreference='Stop'".to_string()];
    if plan.firewall {
        parts.push(firewall::script(exe));
    }
    if plan.wake {
        parts.push(wake_script().to_string());
    }
    if let (Some((loc, _)), Some(tmp)) = (&plan.apps, apps_tmp) {
        let copy = format!(
            "Copy-Item -LiteralPath '{}' -Destination '{}' -Force",
            ps_quote(&tmp.to_string_lossy()),
            ps_quote(&loc.apps.to_string_lossy())
        );
        parts.push(match &loc.service {
            Some(s) => format!(
                "try {{ Stop-Service -Name '{s}' -ErrorAction SilentlyContinue; \
                 Start-Sleep -Milliseconds 500; {copy} }} \
                 finally {{ Start-Service -Name '{s}' -ErrorAction SilentlyContinue }}",
                s = ps_quote(s)
            ),
            None => copy,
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
fn apply_directly(plan: &Plan) -> anyhow::Result<()> {
    use anyhow::Context;
    if let Some((loc, next)) = &plan.apps {
        std::fs::write(&loc.apps, next)
            .with_context(|| format!("writing {}", loc.apps.display()))?;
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

/// Does what is left (see [`plan_for`] for `force`) and returns the new status.
pub fn prepare(exe: &Path, icon: Option<&Path>, force: bool) -> anyhow::Result<ApolloStatus> {
    let plan = plan(exe, icon, force);
    if plan.is_empty() {
        return Ok(apollo::status_for(exe));
    }
    tracing::info!(
        "preparing this PC: firewall {}, streamer app {}, Wake-on-LAN {}",
        plan.firewall,
        plan.apps
            .as_ref()
            .map(|(l, _)| l.name.as_str())
            .unwrap_or("-"),
        plan.wake
    );
    #[cfg(windows)]
    {
        let tmp = match &plan.apps {
            Some((_, next)) => {
                let tmp = std::env::temp_dir()
                    .join(format!("gameunite-apps-{}.json", std::process::id()));
                std::fs::write(&tmp, next)?;
                Some(tmp)
            }
            None => None,
        };
        let result = run_elevated(&script(exe, &plan, tmp.as_deref()));
        if let Some(tmp) = tmp {
            let _ = std::fs::remove_file(tmp);
        }
        result?;
    }
    #[cfg(not(windows))]
    apply_directly(&plan)?;
    Ok(apollo::status_for(exe))
}

/// Where the streamer's tile icon is kept: `<config>/remote/gameunite.png`, written on demand.
pub fn icon_in(config_dir: &Path) -> Option<PathBuf> {
    let dir = config_dir.join("remote");
    std::fs::create_dir_all(&dir).ok()?;
    let icon = dir.join("gameunite.png");
    std::fs::write(&icon, apollo::GAMEUNITE_ICON).ok()?;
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
    fn the_installer_asks_only_when_something_is_missing() {
        let open = Some(FirewallState::Open);
        assert!(
            plan_for(true, open, None, false).is_empty(),
            "an update asks nothing"
        );
        let blocked = plan_for(true, Some(FirewallState::Blocked), None, false);
        assert!(blocked.firewall && blocked.wake && blocked.apps.is_none());
        let missing = plan_for(true, Some(FirewallState::Missing), None, false);
        assert!(missing.firewall);
        let app = plan_for(true, open, Some((located(), "{}".into())), false);
        assert!(!app.firewall && app.wake && app.apps.is_some());
        assert!(
            plan_for(true, None, None, false).is_empty(),
            "unreadable rules: no prompt"
        );
    }

    #[test]
    fn the_button_redoes_the_firewall_and_wake_on_lan() {
        let p = plan_for(true, Some(FirewallState::Open), None, true);
        assert!(p.firewall && p.wake);
    }

    #[test]
    fn linux_and_macos_only_write_the_streamer_app() {
        let p = plan_for(false, None, Some((located(), "{}".into())), true);
        assert!(!p.firewall && !p.wake && p.apps.is_some());
        assert!(plan_for(false, None, None, true).is_empty());
    }

    #[test]
    fn one_script_does_the_firewall_wake_on_lan_and_the_app() {
        let exe = Path::new(r"C:\Users\P\AppData\Local\GameUnite\gameunite.exe");
        let plan = Plan {
            firewall: true,
            apps: Some((located(), "{}".into())),
            wake: true,
        };
        let s = script(
            exe,
            &plan,
            Some(Path::new(r"C:\Temp\gameunite-apps-1.json")),
        );
        assert!(s.starts_with("$ErrorActionPreference='Stop'"));
        let fw = s.find("New-NetFirewallRule").unwrap();
        let wake = s.find("WakeOnMagicPacket").unwrap();
        let copy = s.find("Copy-Item").unwrap();
        assert!(fw < wake && wake < copy);
        assert!(s.contains(
            r"Copy-Item -LiteralPath 'C:\Temp\gameunite-apps-1.json' -Destination 'C:\Program Files\Sunshine\config\apps.json' -Force"
        ));
        assert!(s.contains("Stop-Service -Name 'SunshineService'"));
        assert!(s.contains("finally { Start-Service -Name 'SunshineService'"));

        let only_wake = script(
            exe,
            &Plan {
                wake: true,
                ..Plan::default()
            },
            None,
        );
        assert!(!only_wake.contains("NetFirewallRule") && !only_wake.contains("Copy-Item"));
    }
}
