//! GameUnite's own releases on GitHub: which one a copy is offered, and how versions compare.
//! Shared by the desktop updater (`updates`) and the Android one (`android_update`).

use gu_http::Http;
use serde::de::DeserializeOwned;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    /// The notes, shown on Android only: the desktop updater reads them from `latest.json`.
    #[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

/// `https://api.github.com/repos/<owner>/<repo>/releases`, from the workspace's `repository`
/// field: one place to change when the repository moves.
fn releases_url() -> String {
    let repo = env!("CARGO_PKG_REPOSITORY").trim_end_matches('/');
    let slug = repo.strip_prefix("https://github.com/").unwrap_or(repo);
    format!("https://api.github.com/repos/{slug}/releases")
}

fn get<T: DeserializeOwned>(http: &dyn Http, url: &str) -> Result<T, String> {
    let r = http.get(url)?;
    match r.status {
        200 => serde_json::from_slice(&r.body).map_err(|e| format!("update_invalid: {e}")),
        // Also what a private repository answers without a token.
        404 => Err("update_unavailable".into()),
        s => Err(format!("update_http_{s}")),
    }
}

/// The release a copy at version `current` looks at. A release only follows GitHub's "latest",
/// which is never a pre-release. A pre-release follows every published version, the highest one
/// first, so a tester goes from rc.4 to rc.5 and then to the release. `usable` says whether a
/// release has the file this platform needs: the files are added one by one after the release
/// is created, and an unfinished release must not hide the previous one.
pub fn fetch(
    http: &dyn Http,
    current: &str,
    usable: impl Fn(&Release) -> bool,
) -> Result<Option<Release>, String> {
    if !is_prerelease(current) {
        let latest: Release = get(http, &format!("{}/latest", releases_url()))?;
        return Ok(Some(latest).filter(|r| usable(r)));
    }
    let all: Vec<Release> = get(http, &format!("{}?per_page=30", releases_url()))?;
    Ok(all
        .into_iter()
        .filter(|r| !r.draft && usable(r))
        .reduce(|best, r| {
            if is_newer(&r.tag_name, &best.tag_name) {
                r
            } else {
                best
            }
        }))
}

/// `0.5.0-rc.4`: a version with a suffix.
pub fn is_prerelease(version: &str) -> bool {
    !parts(version).1.is_empty()
}

/// `v0.2.0` and `0.2.0` are the same version.
pub fn version_of(tag: &str) -> &str {
    tag.trim().trim_start_matches('v')
}

/// The numbers before the pre-release suffix and the suffix's identifiers: `0.5.0-rc.1` is
/// `([0, 5, 0], ["rc", "1"])`. Build metadata (`+…`) is dropped.
fn parts(version: &str) -> (Vec<u64>, Vec<&str>) {
    let version = version_of(version).split('+').next().unwrap_or("");
    let (core, pre) = version.split_once('-').unwrap_or((version, ""));
    let numbers = core.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    let pre = pre.split('.').filter(|p| !p.is_empty()).collect();
    (numbers, pre)
}

/// Semver precedence of two pre-release suffixes; no suffix (a release) comes after any suffix.
fn cmp_pre(a: &[&str], b: &[&str]) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    for (x, y) in a.iter().zip(b) {
        let o = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    a.len().cmp(&b.len())
}

/// Strictly newer, semver order: number by number (`0.10.0` is newer than `0.9.0`), and a
/// release is newer than its release candidates (`0.5.0` after `0.5.0-rc.2` after `0.5.0-rc.1`).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let ((a, a_pre), (b, b_pre)) = (parts(latest), parts(current));
    for i in 0..a.len().max(b.len()) {
        match a
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&b.get(i).copied().unwrap_or(0))
        {
            std::cmp::Ordering::Greater => return true,
            std::cmp::Ordering::Less => return false,
            std::cmp::Ordering::Equal => {}
        }
    }
    cmp_pre(&a_pre, &b_pre) == std::cmp::Ordering::Greater
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    fn list(entries: &[(&str, bool, bool)]) -> String {
        let all: Vec<String> = entries
            .iter()
            .map(|(tag, draft, with_file)| {
                let assets = if *with_file {
                    r#"{"name":"latest.json","browser_download_url":"https://example.invalid/l"}"#
                } else {
                    ""
                };
                format!(r#"{{"tag_name":"{tag}","draft":{draft},"assets":[{assets}]}}"#)
            })
            .collect();
        format!("[{}]", all.join(","))
    }

    fn picked(current: &str, entries: &[(&str, bool, bool)]) -> Option<String> {
        let http = FakeHttp::new();
        http.on("releases?per_page", 200, list(entries));
        fetch(&http, current, |r| !r.assets.is_empty())
            .unwrap()
            .map(|r| r.tag_name)
    }

    #[test]
    fn a_pre_release_follows_the_highest_version_whatever_the_order() {
        let all = [
            ("v0.5.0-rc.9", false, true),
            ("v0.5.0-rc.10", false, true),
            ("v0.5.0-rc.2", false, true),
        ];
        assert_eq!(picked("0.5.0-rc.4", &all).as_deref(), Some("v0.5.0-rc.10"));
        let with_release = [all[0], ("v0.5.0", false, true), all[1]];
        assert_eq!(
            picked("0.5.0-rc.4", &with_release).as_deref(),
            Some("v0.5.0")
        );
    }

    #[test]
    fn a_draft_or_unfinished_release_does_not_hide_the_previous_one() {
        let all = [
            ("v0.5.0-rc.6", true, true),
            ("v0.5.0-rc.5", false, false),
            ("v0.5.0-rc.4", false, true),
        ];
        assert_eq!(picked("0.5.0-rc.3", &all).as_deref(), Some("v0.5.0-rc.4"));
        assert_eq!(picked("0.5.0-rc.3", &all[..2]), None);
    }

    #[test]
    fn a_release_never_looks_at_pre_releases() {
        let http = FakeHttp::new();
        http.on("releases/latest", 200, r#"{"tag_name":"v0.5.1"}"#);
        let r = fetch(&http, "0.5.0", |_| true).unwrap().unwrap();
        assert_eq!(r.tag_name, "v0.5.1");
        assert_eq!(http.calls().len(), 1);
    }

    #[test]
    fn versions_compare_number_by_number() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.9.0", "0.10.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(is_newer("v0.2.0", "0.1.0"));
    }

    #[test]
    fn a_release_candidate_is_older_than_its_release() {
        // A copy installed from 0.5.0-rc.1 must be offered 0.5.0.
        assert!(is_newer("0.5.0", "0.5.0-rc.1"));
        assert!(!is_newer("0.5.0-rc.1", "0.5.0"));
        assert!(is_newer("v0.5.0-rc.2", "0.5.0-rc.1"));
        assert!(is_newer("0.5.0-rc.10", "0.5.0-rc.2"));
        assert!(!is_newer("0.5.0-rc.1", "0.5.0-rc.1"));
        assert!(is_newer("0.5.1", "0.5.0-rc.3"));
        assert!(is_newer("0.5.0-rc.1", "0.4.0"));
        // Build metadata does not count.
        assert!(!is_newer("0.5.0+build.7", "0.5.0"));
    }
}
