//! Windows Firewall rules for GameUnite's remote-play host.
//!
//! Windows asks "allow on private/public networks?" the first time a program listens; a
//! dismissed or refused prompt leaves a Block rule, and a Block rule wins over any Allow rule.
//! GameUnite reads the rules from the registry (any user can) and replaces them, once, with
//! its own: every port on private and domain networks, the local subnet only on public ones.

use std::path::Path;

/// Group of the rules GameUnite writes, so they can be found and removed together.
pub const GROUP: &str = "GameUnite";

/// What the inbound rules for one program allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirewallState {
    /// An enabled Allow rule covers private networks and nothing blocks the program.
    Open,
    /// An enabled Block rule targets the program: it wins over every Allow rule.
    Blocked,
    /// No rule: Windows will ask, or silently block when nobody answers.
    Missing,
}

/// One inbound rule as stored in `FirewallPolicy\FirewallRules`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Rule {
    allow: bool,
    active: bool,
    inbound: bool,
    /// Empty: every profile.
    profiles: Vec<String>,
    app: String,
}

/// `v2.10|Action=Allow|Active=TRUE|Dir=In|Profile=Private|App=C:\x.exe|Name=x|`.
fn parse_rule(text: &str) -> Rule {
    let mut rule = Rule::default();
    for field in text.split('|') {
        let Some((key, value)) = field.split_once('=') else {
            continue;
        };
        match key {
            "Action" => rule.allow = value.eq_ignore_ascii_case("Allow"),
            "Active" => rule.active = value.eq_ignore_ascii_case("TRUE"),
            "Dir" => rule.inbound = value.eq_ignore_ascii_case("In"),
            "Profile" => rule.profiles.push(value.to_ascii_lowercase()),
            "App" => rule.app = value.to_string(),
            _ => {}
        }
    }
    rule
}

/// `%LOCALAPPDATA%\x` and friends, then lower case with backslashes, for comparing paths.
fn normalize(path: &str, env: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            break;
        };
        out.push_str(&rest[..start]);
        let name = &after[..end];
        match env(name) {
            Some(value) => out.push_str(&value),
            None => {
                out.push('%');
                out.push_str(name);
                out.push('%');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out.replace('/', "\\").to_lowercase()
}

/// The state of `exe` among the stored rules (the registry values, in any order).
pub fn state_among<'a>(
    rules: impl IntoIterator<Item = &'a str>,
    exe: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> FirewallState {
    let target = normalize(&exe.to_string_lossy(), env);
    let mut open = false;
    for rule in rules.into_iter().map(parse_rule) {
        if !rule.active || !rule.inbound || normalize(&rule.app, env) != target {
            continue;
        }
        if !rule.allow {
            return FirewallState::Blocked;
        }
        if rule.profiles.is_empty() || rule.profiles.iter().any(|p| p == "private") {
            open = true;
        }
    }
    if open {
        FirewallState::Open
    } else {
        FirewallState::Missing
    }
}

/// The state of `exe` on this PC; `None` when the rules cannot be read (or not on Windows).
#[cfg(windows)]
pub fn state(exe: &Path) -> Option<FirewallState> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    let key = winreg::RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules",
            KEY_READ,
        )
        .ok()?;
    let values: Vec<String> = key
        .enum_values()
        .filter_map(Result::ok)
        .map(|(_, v)| v.to_string())
        .collect();
    let env = |name: &str| std::env::var(name).ok();
    Some(state_among(values.iter().map(String::as_str), exe, &env))
}

#[cfg(not(windows))]
pub fn state(_exe: &Path) -> Option<FirewallState> {
    None
}

fn ps_quote(text: &str) -> String {
    text.replace('\'', "''")
}

/// PowerShell, run as administrator: removes every rule of `exe` (the Block ones Windows
/// left included) and adds GameUnite's own.
pub fn script(exe: &Path) -> String {
    let exe = ps_quote(&exe.to_string_lossy());
    format!(
        "$exe = '{exe}'; \
         Get-NetFirewallApplicationFilter -ErrorAction SilentlyContinue | \
           Where-Object {{ $_.Program -eq $exe }} | Get-NetFirewallRule -ErrorAction SilentlyContinue | \
           Remove-NetFirewallRule -ErrorAction SilentlyContinue; \
         foreach ($p in 'TCP','UDP') {{ \
           New-NetFirewallRule -DisplayName \"GameUnite ($p)\" -Group '{GROUP}' -Direction Inbound \
             -Action Allow -Program $exe -Protocol $p -Profile Domain,Private | Out-Null; \
           New-NetFirewallRule -DisplayName \"GameUnite ($p, local subnet)\" -Group '{GROUP}' \
             -Direction Inbound -Action Allow -Program $exe -Protocol $p -Profile Public \
             -RemoteAddress LocalSubnet | Out-Null \
         }}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn env(name: &str) -> Option<String> {
        (name == "LOCALAPPDATA").then(|| r"C:\Users\Player\AppData\Local".to_string())
    }

    fn exe() -> PathBuf {
        PathBuf::from(r"C:\Users\Player\AppData\Local\GameUnite\gameunite.exe")
    }

    const OTHER: &str =
        r"v2.10|Action=Allow|Active=TRUE|Dir=In|Protocol=6|App=C:\Games\x.exe|Name=x|";

    #[test]
    fn a_block_rule_left_by_the_windows_prompt_wins() {
        let rules = [
            OTHER,
            r"v2.10|Action=Allow|Active=TRUE|Dir=In|Protocol=6|Profile=Public|App=c:\users\player\appdata\local\gameunite\gameunite.exe|Name=gameunite.exe|",
            r"v2.10|Action=Block|Active=TRUE|Dir=In|Protocol=17|Profile=Private|App=c:\users\player\appdata\local\gameunite\gameunite.exe|Name=gameunite.exe|",
        ];
        assert_eq!(state_among(rules, &exe(), &env), FirewallState::Blocked);
    }

    #[test]
    fn an_allow_rule_for_private_networks_is_open() {
        let rules = [
            r"v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=6|Profile=Domain|Profile=Private|App=%LOCALAPPDATA%\GameUnite\gameunite.exe|Name=GameUnite (TCP)|EmbedCtxt=GameUnite|",
        ];
        assert_eq!(state_among(rules, &exe(), &env), FirewallState::Open);
        let every_profile = [
            r"v2.10|Action=Allow|Active=TRUE|Dir=In|App=C:/Users/Player/AppData/Local/GameUnite/gameunite.exe|",
        ];
        assert_eq!(
            state_among(every_profile, &exe(), &env),
            FirewallState::Open
        );
    }

    #[test]
    fn public_only_disabled_outbound_or_other_programs_are_missing() {
        let rules = [
            OTHER,
            r"v2.10|Action=Allow|Active=TRUE|Dir=In|Profile=Public|App=c:\users\player\appdata\local\gameunite\gameunite.exe|",
            r"v2.10|Action=Allow|Active=FALSE|Dir=In|Profile=Private|App=c:\users\player\appdata\local\gameunite\gameunite.exe|",
            r"v2.10|Action=Allow|Active=TRUE|Dir=Out|Profile=Private|App=c:\users\player\appdata\local\gameunite\gameunite.exe|",
            r"v2.10|Action=Block|Active=FALSE|Dir=In|Profile=Private|App=c:\users\player\appdata\local\gameunite\gameunite.exe|",
        ];
        assert_eq!(state_among(rules, &exe(), &env), FirewallState::Missing);
        assert_eq!(state_among([], &exe(), &env), FirewallState::Missing);
    }

    #[test]
    fn the_script_removes_the_old_rules_then_opens_private_and_the_public_subnet() {
        let s = script(Path::new(
            r"C:\Users\O'Neil\AppData\Local\GameUnite\gameunite.exe",
        ));
        assert!(s.contains(r"$exe = 'C:\Users\O''Neil\AppData\Local\GameUnite\gameunite.exe'"));
        let remove = s.find("Remove-NetFirewallRule").unwrap();
        let add = s.find("New-NetFirewallRule").unwrap();
        assert!(remove < add, "old rules go first");
        assert!(s.contains("-Profile Domain,Private"));
        assert!(s.contains("-Profile Public -RemoteAddress LocalSubnet"));
        assert!(s.contains("'TCP','UDP'"));
    }
}
