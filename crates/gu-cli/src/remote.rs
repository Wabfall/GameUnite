//! Remote play, on the console.

use super::*;

impl Console<'_> {
    pub(super) fn remote_hosts(&self) -> anyhow::Result<String> {
        let dir = self.paths.config_dir.join("remote");
        let hosts = gu_app::remote_client::load_hosts(&dir);
        let networks = gu_app::network::Networks::of_this_computer(&dir);
        let mut out = String::new();
        for h in hosts {
            let secrets = remote_secrets(self.paths);
            let state = match gu_app::remote_client::probe(&h, secrets.as_ref(), &networks) {
                gu_app::remote_client::HostState::Online => "online",
                gu_app::remote_client::HostState::NoAnswer => "no answer",
                gu_app::remote_client::HostState::Away => "another network",
            };
            out.push_str(&format!("{}\t{}\t{}\n", h.name, h.addr, state));
        }
        if out.is_empty() {
            out.push_str("no host paired\n");
        }
        Ok(out)
    }

    pub(super) fn remote_pair(&self, host: &str) -> anyhow::Result<String> {
        let (addr, fingerprint, name) = if let Ok(addr) = host.parse::<std::net::SocketAddr>() {
            let fp = gu_link::client::fetch_fingerprint(addr, std::time::Duration::from_secs(5))?;
            (addr, fp, host.to_owned())
        } else {
            let found = gu_link::mdns::Mdns::new()?
                .browse(std::time::Duration::from_secs(3))?
                .into_iter()
                .find(|h| {
                    h.id == *host
                        || h.name == *host
                        || h.addresses
                            .iter()
                            .any(|ip| format!("{ip}:{}", h.port) == *host)
                })
                .ok_or_else(|| anyhow!("no host {host} found on the network"))?;
            let addr = found
                .addresses
                .first()
                .map(|ip| format!("{ip}:{}", found.port))
                .ok_or_else(|| anyhow!("{host} announced no address"))?
                .parse()?;
            (addr, found.fingerprint, found.name)
        };
        let client = gu_app::remote_client::pairing_client(addr, &fingerprint)?;
        let local = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "GameUnite".into());
        // The host shows its code only once asked, so ask before reading it.
        client.start_pairing(&local)?;
        eprint!("code shown on {name}: ");
        let code = read_line()?;
        let paired = gu_app::remote_client::finish_pairing(
            &self.paths.config_dir.join("remote"),
            remote_secrets(self.paths).as_ref(),
            &client,
            addr,
            &fingerprint,
            code.trim(),
        )?;
        Ok(format!("paired with {}\n", paired.name))
    }

    pub(super) fn remote_library(&self, host: &str) -> anyhow::Result<String> {
        let dir = self.paths.config_dir.join("remote");
        let paired = gu_app::remote_client::load_hosts(&dir)
            .into_iter()
            .find(|h| h.id == *host || h.name == *host)
            .ok_or_else(|| anyhow!("no paired host {host}"))?;
        let client =
            gu_app::remote_client::client_for(&paired, remote_secrets(self.paths).as_ref())?;
        Ok(serde_json::to_string_pretty(&client.library()?)? + "\n")
    }

    pub(super) fn prepare_host(&self) -> anyhow::Result<String> {
        let exe = std::env::current_exe()?;
        let icon = gu_app::host_prep::icon_in(&self.paths.config_dir);
        let http = http()?;
        let host = gu_app::host_prep::Host {
            paths: self.paths,
            http: &http,
            secrets: &KeyringSecrets,
            // The installer never installs a streamer: the player asks for it in Settings.
            install_streamer: false,
        };
        let st = gu_app::host_prep::prepare(&host, &exe, icon.as_deref(), false)?;
        Ok(format!(
            "streamer: {}\nGameUnite app: {}\nfirewall: {}\n",
            st.name.as_deref().unwrap_or("none"),
            if st.app_present { "ready" } else { "missing" },
            match st.firewall_open {
                Some(true) => "open",
                Some(false) => "closed",
                None => "not checked",
            }
        ))
    }

    pub(super) fn write_stream_app(&self, icon: Option<&Path>) -> anyhow::Result<String> {
        let exe = std::env::current_exe()?;
        let written = gu_app::host_prep::write_stream_app(&exe, icon)?;
        Ok(if written {
            "GameUnite app written\n".into()
        } else {
            "GameUnite app already there\n".into()
        })
    }
}

/// Where the app keeps the tokens of paired hosts.
fn remote_secrets(paths: &AppPaths) -> Arc<dyn credentials::Secrets> {
    credentials::platform_secrets(&paths.config_dir, false)
}
