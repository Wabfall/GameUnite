//! The emulators, their settings, the pads and RetroAchievements, on the console.

use super::*;

impl Console<'_> {
    pub(super) fn emulators(&self) -> anyhow::Result<String> {
        let src = self.sources();
        let mut out = String::new();
        for (system, exe) in gu_app::resolve::default_programs(&src, &RealEnv) {
            match gu_emu::detect(&exe, &gu_emu::RealDirs) {
                Some(d) => out.push_str(&format!(
                    "{system}: {} ({:?}) {}\n",
                    d.def.name,
                    d.layout,
                    d.root.display()
                )),
                None => out.push_str(&format!("{system}: {} (unknown)\n", exe.display())),
            }
        }
        Ok(out)
    }

    pub(super) fn prepare(&self, game: &str, dry_run: bool) -> anyhow::Result<String> {
        let lib = self.library()?;
        let src = self.sources();
        let id = game_ref(&lib, game)?;
        let target = prepare(&src, &lib, id, None, &RealEnv)?;
        let gu_app::resolve::Plan::Command(r) = &target.plan else {
            bail!("{game} is a store game: no emulator");
        };
        let p = gu_app::prepare::Preparer::from_paths(
            self.paths,
            gu_app::prepare::sources(self.settings, self.paths, Arc::new(KeyringSecrets)),
        );
        let report = p
            .run(
                &r.program,
                &target.system_id,
                Path::new(&target.script_path),
                id,
                dry_run,
            )
            .ok_or_else(|| anyhow!("{} is not an emulator GameUnite knows", r.program.display()))?;
        Ok(gu_app::prepare::report_text(&report))
    }

    pub(super) fn release(&self, id: &str, domain: Option<&str>) -> anyhow::Result<String> {
        let src = self.sources();
        let exe = gu_app::emulators::present(&src, &RealEnv)
            .remove(id)
            .ok_or_else(|| anyhow!("{id} was not found"))?;
        let p = gu_app::prepare::Preparer::from_paths(self.paths, Vec::new());
        let report = p.release(id, domain.and_then(gu_emu::Domain::parse), &exe)?;
        Ok(gu_app::prepare::report_text(&report))
    }

    pub(super) fn install(&self, id: &str) -> anyhow::Result<String> {
        let http = http()?;
        gu_app::emulators::install_now(self.paths, &http, id)?;
        Ok(format!(
            "{id} installed in {}\n",
            self.paths.emulators_dir().join(id).display()
        ))
    }

    pub(super) fn update(&self, only: Option<&str>) -> anyhow::Result<String> {
        let http = http()?;
        let src = load_sources(self.settings, self.home, &self.paths.systems_dir());
        let mut out = String::new();
        for row in gu_app::emulators::rows(self.paths, &src, &[], &gu_launcher::RealEnv) {
            if row.update.is_some() && only.is_none_or(|o| o == row.id) {
                gu_app::emulators::install_now(self.paths, &http, &row.id)?;
                out.push_str(&format!(
                    "{} → {}\n",
                    row.id,
                    row.update.unwrap_or_default()
                ));
            }
        }
        Ok(if out.is_empty() {
            "everything is up to date\n".into()
        } else {
            out
        })
    }

    pub(super) fn uninstall(&self, id: &str, keep_data: bool) -> anyhow::Result<String> {
        gu_app::emulators::uninstall_now(self.paths, id, keep_data)?;
        Ok(format!("{id} uninstalled\n"))
    }

    pub(super) fn pads(&self) -> anyhow::Result<String> {
        let file = self.paths.emulators_config_dir().join("players.json");
        let players = gu_pads::players::assign(
            &gu_pads::sdl::Sdl3::locate().pads(),
            &gu_pads::players::load(&file),
        );
        let mut out = String::new();
        for p in players {
            let slot = p
                .pad
                .xinput_slot
                .map(|s| s.to_string())
                .unwrap_or_else(|| "-".into());
            out.push_str(&format!(
                "P{}  {}  raw={} xinput={} index={} slot={} sensors={}\n",
                p.n,
                p.pad.name,
                p.pad.guid_raw,
                p.pad.guid_xinput,
                p.pad.index,
                slot,
                p.pad.sensors
            ));
        }
        Ok(out)
    }

    pub(super) fn display(&self, arg: &str) -> anyhow::Result<String> {
        let file = self.paths.cache_dir.join("display-target.json");
        if arg == "clear" {
            gu_quality::target::set_override(&file, None)?;
            Ok("screen: the PC's own\n".into())
        } else {
            let d = gu_quality::target::parse(arg)
                .ok_or_else(|| anyhow!("--display: expected WxH[@Hz] or clear, got {arg}"))?;
            gu_quality::target::set_override(&file, Some(d))?;
            Ok(format!("screen: {}×{} @ {} Hz\n", d.width, d.height, d.hz))
        }
    }

    pub(super) fn quality(&self) -> anyhow::Result<String> {
        let info = gu_app::quality::quality_info(
            &gu_quality::hardware::Probe,
            &self.paths.cache_dir.join("display-target.json"),
            &self.settings.quality,
            0,
        );
        let mut out = String::new();
        out.push_str(&format!(
            "graphics card: {}\n",
            info.gpu
                .as_ref()
                .map(|g| g.name.as_str())
                .unwrap_or("unknown")
        ));
        out.push_str(&format!(
            "screen: {}×{} @ {} Hz\n",
            info.display.width, info.display.height, info.display.hz
        ));
        if let Some(d) = info.display_override {
            out.push_str(&format!(
                "asked screen: {}×{} @ {} Hz\n",
                d.width, d.height, d.hz
            ));
        }
        out.push_str(&format!("automatic level: {}\n", tier_name(info.auto_tier)));
        out.push_str(&format!("level in use: {}\n", tier_name(info.tier)));

        let src = self.sources();
        let mut found: std::collections::BTreeMap<&'static str, Vec<String>> =
            std::collections::BTreeMap::new();
        for (system, exe) in gu_app::resolve::default_programs(&src, &RealEnv) {
            if let Some(det) = gu_emu::detect(&exe, &gu_emu::RealDirs) {
                found.entry(det.def.id).or_default().push(system);
            }
        }
        for (id, systems) in found {
            let Some(system) = systems
                .iter()
                .find(|s| gu_quality::scale::native_height(s.as_str()).is_some())
            else {
                continue;
            };
            let cap = gu_quality::scale::cap(id, info.tier);
            let f = gu_quality::scale::factor(system, info.display.height, info.tier, cap);
            let name = gu_emu::by_id(id).map(|d| d.name).unwrap_or(id);
            out.push_str(&format!("{name} ({system}): ×{f}\n"));
        }
        Ok(out)
    }

    pub(super) fn cheevos_login(&self) -> anyhow::Result<String> {
        let (user, key, password) = (read_line()?, read_line()?, read_line()?);
        gu_app::cheevos::login(
            &KeyringSecrets,
            &http()?,
            user.trim(),
            key.trim(),
            password.trim_end_matches(['\r', '\n']),
        )?;
        Ok("account saved\n".into())
    }

    pub(super) fn cheevos_logout(&self) -> anyhow::Result<String> {
        credentials::clear_ra(&KeyringSecrets)?;
        Ok("account removed\n".into())
    }

    pub(super) fn cheevos_status(&self) -> anyhow::Result<String> {
        let mut out = String::new();
        match credentials::get_ra_account(&KeyringSecrets) {
            Some((user, _)) => out.push_str(&format!("account: {user}\n")),
            None => out.push_str("account: none\n"),
        }
        let token = credentials::get_ra_token(&KeyringSecrets);
        let source = gu_app::cheevos::CheevosSource {
            secrets: Arc::new(KeyringSecrets),
            hardcore: self.settings.cheevos.hardcore,
        };
        for (id, inst) in &gu_app::emulators::installed(self.paths).emulators {
            let exe = self.paths.emulators_dir().join(id).join(&inst.exe);
            let Some(det) = gu_emu::detect(&exe, &gu_emu::RealDirs) else {
                out.push_str(&format!("{id}: emulator not found\n"));
                continue;
            };
            if token.is_none() {
                out.push_str(&format!("{id}: no token\n"));
                continue;
            }
            let ctx = PrepareCtx {
                emulator: &det,
                system: "",
                game_path: Path::new(""),
                game_id: 0,
            };
            let intents = match source.intents(&ctx) {
                Ok(i) => i,
                Err(e) => {
                    out.push_str(&format!("{id}: error: {e:#}\n"));
                    continue;
                }
            };
            let reg_path = self
                .paths
                .emulators_config_dir()
                .join(id)
                .join("registre.json");
            let mut reg = gu_emu::Registry::load(&reg_path);
            let report = gu_emu::apply(
                &det,
                &intents,
                &mut reg,
                &gu_emu::ApplyOpts {
                    dry_run: true,
                    is_running: &|_: &Path| false,
                    env: &gu_emu::RealDirs,
                    now: gu_core::time::now(),
                },
            );
            if report.written.is_empty() && report.by_hand.is_empty() {
                out.push_str(&format!("{id}: up to date\n"));
            } else {
                out.push_str(&format!("{id}: {} to write\n", report.written.len()));
            }
            for e in &report.errors {
                out.push_str(&format!("{id}: {e}\n"));
            }
        }
        Ok(out)
    }
}

fn tier_name(t: gu_quality::Tier) -> &'static str {
    match t {
        gu_quality::Tier::Light => "light",
        gu_quality::Tier::Medium => "medium",
        gu_quality::Tier::High => "high",
        gu_quality::Tier::VeryHigh => "very high",
    }
}
