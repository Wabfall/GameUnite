//! `es_find_rules.xml`: how to find emulators and cores.

use crate::xml::{parse_document, Element};
use crate::EsdeError;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    WinRegistryPath,
    WinRegistryValue,
    SystemPath,
    StaticPath,
    CorePath,
    /// Android package/activity (`com.retroarch.aarch64/...`); used by A1.
    AndroidPackage,
}

impl RuleKind {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "winregistrypath" => RuleKind::WinRegistryPath,
            "winregistryvalue" => RuleKind::WinRegistryValue,
            "systempath" => RuleKind::SystemPath,
            "staticpath" => RuleKind::StaticPath,
            "corepath" => RuleKind::CorePath,
            "androidpackage" => RuleKind::AndroidPackage,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RuleKind::WinRegistryPath => "winregistrypath",
            RuleKind::WinRegistryValue => "winregistryvalue",
            RuleKind::SystemPath => "systempath",
            RuleKind::StaticPath => "staticpath",
            RuleKind::CorePath => "corepath",
            RuleKind::AndroidPackage => "androidpackage",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub kind: RuleKind,
    pub entries: Vec<String>,
}

/// Rules by upper-case emulator or core name, in file order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FindRules {
    pub emulators: HashMap<String, Vec<Rule>>,
    pub cores: HashMap<String, Vec<Rule>>,
}

impl FindRules {
    /// Custom rules replace bundled ones with the same name, as in ES-DE.
    pub fn merge(mut self, custom: FindRules) -> FindRules {
        self.emulators.extend(custom.emulators);
        self.cores.extend(custom.cores);
        self
    }
}

pub fn parse_find_rules(xml: &str) -> Result<FindRules, EsdeError> {
    let roots = parse_document(xml).map_err(EsdeError::Xml)?;
    let list = roots
        .iter()
        .find(|e| e.name == "ruleList")
        .ok_or_else(|| EsdeError::Xml("missing <ruleList>".into()))?;
    let mut out = FindRules::default();
    for e in list.elements() {
        let target = match e.name.as_str() {
            "emulator" => &mut out.emulators,
            "core" => &mut out.cores,
            _ => continue,
        };
        if let Some(name) = e.attr("name") {
            target.insert(name.to_uppercase(), parse_rules(e));
        }
    }
    Ok(out)
}

fn parse_rules(e: &Element) -> Vec<Rule> {
    e.children_named("rule")
        .filter_map(|r| {
            let kind = RuleKind::parse(r.attr("type")?)?;
            let entries = r
                .children_named("entry")
                .map(|x| x.text().trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            Some(Rule { kind, entries })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"<?xml version="1.0"?>
<ruleList>
    <emulator name="RETROARCH">
        <rule type="winregistrypath"><entry>retroarch.exe</entry></rule>
        <rule type="staticpath">
            <entry>%ESPATH%\Emulators\RetroArch\retroarch.exe</entry>
            <entry>%ESPATH%\..\Emulators\RetroArch\retroarch.exe</entry>
        </rule>
    </emulator>
    <core name="RETROARCH">
        <rule type="corepath"><entry>%EMUPATH%\cores</entry></rule>
    </core>
    <emulator name="os-shell">
        <rule type="systempath"><entry>cmd.exe</entry></rule>
        <rule type="unknownkind"><entry>x</entry></rule>
    </emulator>
</ruleList>"#;

    #[test]
    fn parses_rules_in_order() {
        let r = parse_find_rules(BASE).unwrap();
        let ra = &r.emulators["RETROARCH"];
        assert_eq!(ra.len(), 2);
        assert_eq!(ra[0].kind, RuleKind::WinRegistryPath);
        assert_eq!(ra[1].entries.len(), 2);
        assert_eq!(r.cores["RETROARCH"][0].kind, RuleKind::CorePath);
        assert_eq!(
            r.emulators["OS-SHELL"].len(),
            1,
            "names are upper-cased, unknown kinds skipped"
        );
    }

    #[test]
    fn android_package_rules_parse() {
        let r = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH"><rule type="androidpackage"><entry>com.retroarch.aarch64/com.retroarch.browser.retroactivity.RetroActivityFuture</entry></rule></emulator></ruleList>"#,
        )
        .unwrap();
        assert_eq!(r.emulators["RETROARCH"][0].kind, RuleKind::AndroidPackage);
    }

    #[test]
    fn custom_rules_replace_same_name() {
        let base = parse_find_rules(BASE).unwrap();
        let custom = parse_find_rules(
            r#"<ruleList><emulator name="RETROARCH"><rule type="staticpath"><entry>C:\RA\retroarch.exe</entry></rule></emulator></ruleList>"#,
        )
        .unwrap();
        let merged = base.merge(custom);
        assert_eq!(merged.emulators["RETROARCH"].len(), 1);
        assert_eq!(
            merged.emulators["RETROARCH"][0].entries[0],
            r"C:\RA\retroarch.exe"
        );
        assert!(merged.emulators.contains_key("OS-SHELL"));
        assert!(merged.cores.contains_key("RETROARCH"));
    }
}
