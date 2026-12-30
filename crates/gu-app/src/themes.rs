//! Themes (spec §10.2): a folder with `theme.json`, and optionally `theme.css` and font files.
//! "Salon" is built in; the user's themes are in `<configuration>\themes\`. Built-in themes are
//! never changed; a broken theme is reported and replaced by Salon.

use crate::settings::valid_theme_id;
use crate::settings_edit::set_path;
use gu_library::{Shape, ROW_TYPES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

pub const SALON: &str = "salon";
pub const SALON_JSON: &str = include_str!("../../../themes/salon/theme.json");
const FONT_EXTENSIONS: [&str; 4] = ["woff2", "woff", "ttf", "otf"];
const MAX_CSS: u64 = 256 * 1024;
const AUDIO_EXTENSIONS: [&str; 3] = ["ogg", "wav", "mp3"];
const IMAGE_EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
const VIDEO_EXTENSIONS: [&str; 2] = ["webm", "mp4"];
const MAX_SOUND: u64 = 1024 * 1024;
const MAX_IMAGE: u64 = 8 * 1024 * 1024;
const MAX_VIDEO: u64 = 64 * 1024 * 1024;
/// The interface sounds of `ui/src/lib/sfx.ts`.
pub const SOUND_KEYS: [&str; 9] = [
    "move", "accept", "back", "tab", "bump", "open", "toggle", "launch", "error",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeColors {
    pub background: String,
    pub surface: String,
    pub glass: String,
    pub glass_opacity: f64,
    pub text: String,
    pub accent: String,
    pub accent_text: String,
    pub favorite: String,
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            background: "#0b0c10".into(),
            surface: "#15171d".into(),
            glass: "#2a2c36".into(),
            glass_opacity: 0.55,
            text: "#f4f5f7".into(),
            accent: "#f4f5f7".into(),
            accent_text: "#0b0c10".into(),
            favorite: "#ff5a6e".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeFont {
    pub family: String,
    /// A file of the theme's folder.
    pub file: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeFonts {
    pub display: Option<ThemeFont>,
    pub text: Option<ThemeFont>,
}

/// Percent of the default width.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeSizes {
    pub tile: u32,
    pub poster: u32,
    pub system: u32,
}

impl Default for ThemeSizes {
    fn default() -> Self {
        Self {
            tile: 100,
            poster: 100,
            system: 100,
        }
    }
}

/// The focused tile (spec 2026-11-13 §1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeFocus {
    /// Percent of the tile's size.
    pub scale: u32,
    pub tilt: bool,
    pub bounce: bool,
    pub glow: Option<String>,
    /// Pixels; used only with `glow`.
    pub glow_size: u32,
    /// Pixels, in the accent color.
    pub outline: u32,
    /// Opacity of the drop shadow.
    pub shadow: f64,
}

impl Default for ThemeFocus {
    fn default() -> Self {
        Self {
            scale: 110,
            tilt: true,
            bounce: false,
            glow: None,
            glow_size: 24,
            outline: 0,
            shadow: 0.6,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TextOnImage {
    /// The theme's text color.
    #[default]
    Theme,
    /// Dark or light from the background's brightness.
    Auto,
}

/// Home layouts the interface knows (`ui/src/layouts/index.ts`).
pub const LAYOUTS: [&str; 1] = ["rows"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeBackdrop {
    /// Pixels of blur of a cover shown as background.
    pub blur: u32,
    /// Brightness of that blurred cover, 0 to 1.
    pub dim: f64,
    /// White veil over the background, 0 to 1 (light themes).
    pub lift: f64,
    /// An image or video of the theme's folder.
    pub layer: Option<ThemeLayer>,
}

impl Default for ThemeBackdrop {
    fn default() -> Self {
        Self {
            blur: 18,
            dim: 0.75,
            lift: 0.0,
            layer: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LayerPlace {
    /// On top of the game's image and video, under the gradients.
    #[default]
    Over,
    /// Instead of the game's image and video.
    Replace,
}

/// An image or looping video of the theme's folder, part of the background.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeLayer {
    pub file: String,
    pub place: LayerPlace,
    pub opacity: f64,
}

impl Default for ThemeLayer {
    fn default() -> Self {
        Self {
            file: String::new(),
            place: LayerPlace::Over,
            opacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Animations {
    #[default]
    Normal,
    Reduced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Theme {
    pub name: String,
    pub version: String,
    pub author: String,
    pub colors: ThemeColors,
    pub fonts: ThemeFonts,
    pub sizes: ThemeSizes,
    /// Row type → default shape of its tiles.
    pub shapes: BTreeMap<String, Shape>,
    /// Percent of the default corner radius.
    pub radius: u32,
    pub backdrop: ThemeBackdrop,
    /// Height of the focused home row, percent of the window.
    pub anchor: u32,
    pub videos: bool,
    pub animations: Animations,
    /// Home layout, one of `LAYOUTS`.
    pub layout: String,
    pub focus: ThemeFocus,
    pub text_on_image: TextOnImage,
    /// System id → accent color on that system's pages.
    pub accents: BTreeMap<String, String>,
    /// Sound key (`SOUND_KEYS`) -> file of the theme.
    pub sounds: BTreeMap<String, String>,
    /// Preview image, a file of the theme.
    pub preview: Option<String>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: "Salon".into(),
            version: "1.0".into(),
            author: "GameUnite".into(),
            colors: ThemeColors::default(),
            fonts: ThemeFonts::default(),
            sizes: ThemeSizes::default(),
            shapes: BTreeMap::new(),
            radius: 100,
            backdrop: ThemeBackdrop::default(),
            anchor: 55,
            videos: true,
            animations: Animations::Normal,
            layout: "rows".into(),
            focus: ThemeFocus::default(),
            text_on_image: TextOnImage::Theme,
            accents: BTreeMap::new(),
            sounds: BTreeMap::new(),
            preview: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub preview: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FontFace {
    pub family: String,
    /// Served by `gu://localhost/theme/<file>`.
    pub file: String,
}

/// The active theme as the interface applies it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ThemeView {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    /// CSS variables set on `:root`.
    pub vars: BTreeMap<String, String>,
    pub fonts: Vec<FontFace>,
    /// `theme.css`, loaded after the base theme.
    pub css: Option<String>,
    pub videos: bool,
    pub reduced_motion: bool,
    pub theme: Theme,
    /// The theme asked for could not be used (Salon is shown instead).
    pub warning: Option<String>,
}

pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 => h.to_string(),
        _ => return None,
    };
    let v = u32::from_str_radix(&full, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// A folder name from a theme name: lower case, accents dropped, `-` between words.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let mut s: String = out.trim_end_matches('-').chars().take(34).collect();
    s = s.trim_end_matches('-').to_string();
    if s.is_empty() {
        "theme".into()
    } else {
        s
    }
}

fn safe_file(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && !name.starts_with('.')
}

fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// A plain file name of the theme's folder, with an allowed extension, at most `max` bytes.
fn file_ok(dir: Option<&Path>, name: &str, exts: &[&str], max: u64) -> bool {
    if !safe_file(name)
        || name.contains([' ', '%', '#', '?'])
        || !exts.contains(&ext_of(name).as_str())
    {
        return false;
    }
    dir.is_none_or(|d| std::fs::metadata(d.join(name)).is_ok_and(|m| m.is_file() && m.len() <= max))
}

/// Refusals: `theme_invalid:<path>`.
pub fn check(t: &Theme, dir: Option<&Path>) -> Result<(), String> {
    let wrong = wrong_value(t)
        .or_else(|| wrong_file(t, dir))
        .or_else(|| wrong_font(t, dir));
    wrong.map_or(Ok(()), |what| Err(format!("theme_invalid:{what}")))
}

/// The first color or number out of its bounds.
fn wrong_value(t: &Theme) -> Option<String> {
    let c = &t.colors;
    let colors = [
        ("background", &c.background),
        ("surface", &c.surface),
        ("glass", &c.glass),
        ("text", &c.text),
        ("accent", &c.accent),
        ("accentText", &c.accent_text),
        ("favorite", &c.favorite),
    ];
    if let Some((k, _)) = colors.iter().find(|(_, v)| rgb(v).is_none()) {
        return Some(format!("colors.{k}"));
    }
    if let Some((k, _)) = t.accents.iter().find(|(_, c)| rgb(c).is_none()) {
        return Some(format!("accents.{k}"));
    }
    let part = |v: f64| (0.0..=1.0).contains(&v);
    let size = |v: u32| (50..=200).contains(&v);
    let (b, f) = (&t.backdrop, &t.focus);
    let bounds = [
        ("colors.glassOpacity", part(c.glass_opacity)),
        ("sizes.tile", size(t.sizes.tile)),
        ("sizes.poster", size(t.sizes.poster)),
        ("sizes.system", size(t.sizes.system)),
        ("radius", t.radius <= 300),
        ("backdrop.blur", b.blur <= 60),
        ("backdrop.dim", part(b.dim)),
        ("backdrop.lift", part(b.lift)),
        ("layout", LAYOUTS.contains(&t.layout.as_str())),
        ("focus.scale", (100..=130).contains(&f.scale)),
        (
            "focus.glow",
            f.glow.as_deref().is_none_or(|g| rgb(g).is_some()),
        ),
        ("focus.glowSize", f.glow_size <= 60),
        ("focus.outline", f.outline <= 8),
        ("focus.shadow", part(f.shadow)),
        ("anchor", (35..=75).contains(&t.anchor)),
        (
            "shapes",
            t.shapes.keys().all(|k| ROW_TYPES.contains(&k.as_str())),
        ),
    ];
    let wrong = bounds.iter().find(|(_, ok)| !ok);
    wrong.map(|(k, _)| k.to_string())
}

/// The first picture, video or sound that is missing, too large or of another kind.
fn wrong_file(t: &Theme, dir: Option<&Path>) -> Option<String> {
    if let Some(l) = &t.backdrop.layer {
        let video = VIDEO_EXTENSIONS.contains(&ext_of(&l.file).as_str());
        let file = if video {
            file_ok(dir, &l.file, &VIDEO_EXTENSIONS, MAX_VIDEO)
        } else {
            file_ok(dir, &l.file, &IMAGE_EXTENSIONS, MAX_IMAGE)
        };
        if !file || !(0.0..=1.0).contains(&l.opacity) {
            return Some("backdrop.layer".into());
        }
    }
    let sound =
        |k: &str, f: &str| SOUND_KEYS.contains(&k) && file_ok(dir, f, &AUDIO_EXTENSIONS, MAX_SOUND);
    if let Some((k, _)) = t.sounds.iter().find(|(k, f)| !sound(k, f)) {
        return Some(format!("sounds.{k}"));
    }
    let preview = t.preview.as_deref();
    preview
        .is_some_and(|p| !file_ok(dir, p, &IMAGE_EXTENSIONS, MAX_IMAGE))
        .then(|| "preview".into())
}

fn wrong_font(t: &Theme, dir: Option<&Path>) -> Option<String> {
    for (k, f) in [("display", &t.fonts.display), ("text", &t.fonts.text)] {
        let Some(f) = f else { continue };
        let ext_ok = Path::new(&f.file)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| FONT_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
        let family_ok =
            !f.family.trim().is_empty() && !f.family.contains(['"', ';', '{', '}', '\\']);
        let present = dir.is_none_or(|d| d.join(&f.file).is_file());
        if !safe_file(&f.file)
            || f.file.contains([' ', '%', '#', '?'])
            || !ext_ok
            || !family_ok
            || !present
        {
            return Some(format!("fonts.{k}"));
        }
    }
    None
}

fn triplet(hex: &str) -> String {
    let (r, g, b) = rgb(hex).unwrap_or((0, 0, 0));
    format!("{r}, {g}, {b}")
}

fn ratio(percent: u32) -> String {
    format!("{}", percent as f64 / 100.0)
}

/// The theme as CSS variables (the names `salon.css` uses).
pub fn css_vars(t: &Theme) -> BTreeMap<String, String> {
    let c = &t.colors;
    let mut v = BTreeMap::new();
    let mut put = |k: &str, val: String| {
        v.insert(k.to_string(), val);
    };
    put("--ink", c.background.clone());
    put("--ink-rgb", triplet(&c.background));
    put("--ink-2", c.surface.clone());
    put(
        "--glass",
        format!("rgba({}, {})", triplet(&c.glass), c.glass_opacity),
    );
    put("--fg", c.text.clone());
    put("--fg-rgb", triplet(&c.text));
    put("--glass-hi", format!("rgba({}, .16)", triplet(&c.text)));
    // The greys (`--fg-dim`, `--fg-faint`) are made from `--fg-rgb` by the styles: written here,
    // they would win over the ones of a system set to more contrast (system.css).
    put("--accent", c.accent.clone());
    put("--on-accent", c.accent_text.clone());
    put("--heart", c.favorite.clone());
    put("--k-tile", ratio(t.sizes.tile));
    put("--k-poster", ratio(t.sizes.poster));
    put("--k-sys", ratio(t.sizes.system));
    put("--rk", ratio(t.radius));
    put("--bg-blur", format!("{}px", t.backdrop.blur));
    put("--bg-dim", format!("{}", t.backdrop.dim));
    put("--anchor-base", format!("{}vh", t.anchor));
    let f = &t.focus;
    put("--focus-scale", ratio(f.scale));
    put("--focus-tilt", if f.tilt { "1" } else { "0" }.into());
    put(
        "--focus-glow",
        f.glow.clone().unwrap_or_else(|| "transparent".into()),
    );
    put(
        "--focus-glow-size",
        format!("{}px", if f.glow.is_some() { f.glow_size } else { 0 }),
    );
    put("--focus-outline", format!("{}px", f.outline));
    put("--focus-shadow", format!("{}", f.shadow));
    put(
        "--focus-anim",
        if f.bounce {
            "gu-bounce .36s cubic-bezier(.2,.8,.2,1)"
        } else {
            "none"
        }
        .into(),
    );
    put("--bg-lift", format!("{}", t.backdrop.lift));
    if let Some(f) = &t.fonts.display {
        put(
            "--display",
            format!("\"{}\", \"Inter Tight\", system-ui, sans-serif", f.family),
        );
    }
    if let Some(f) = &t.fonts.text {
        put(
            "--text",
            format!("\"{}\", \"Inter\", system-ui, sans-serif", f.family),
        );
    }
    v
}

fn view(
    id: &str,
    builtin: bool,
    t: Theme,
    css: Option<String>,
    warning: Option<String>,
) -> ThemeView {
    ThemeView {
        id: id.to_string(),
        name: t.name.clone(),
        builtin,
        vars: css_vars(&t),
        fonts: [&t.fonts.display, &t.fonts.text]
            .into_iter()
            .flatten()
            .map(|f| FontFace {
                family: f.family.clone(),
                file: f.file.clone(),
            })
            .collect(),
        css,
        videos: t.videos,
        reduced_motion: t.animations == Animations::Reduced,
        theme: t,
        warning,
    }
}

fn salon() -> Theme {
    serde_json::from_str(SALON_JSON).expect("built-in theme.json is valid")
}

fn read_user(themes_dir: &Path, id: &str) -> Result<(Theme, Option<String>), String> {
    if !valid_id(id) {
        return Err(format!("theme_invalid:{id}"));
    }
    let dir = themes_dir.join(id);
    let text = std::fs::read_to_string(dir.join("theme.json")).map_err(|e| format!("{id}: {e}"))?;
    let t: Theme = serde_json::from_str(&text).map_err(|e| format!("{id}: {e}"))?;
    check(&t, Some(&dir)).map_err(|e| format!("{id}: {e}"))?;
    let css_path = dir.join("theme.css");
    let css = match std::fs::metadata(&css_path) {
        Ok(m) if m.len() <= MAX_CSS => std::fs::read_to_string(&css_path).ok(),
        _ => None,
    };
    Ok((t, css))
}

/// A user theme folder name (`salon` is built in).
pub fn valid_id(id: &str) -> bool {
    valid_theme_id(id) && id != SALON
}

/// The theme asked for, or Salon with a warning.
pub fn load(themes_dir: &Path, id: &str) -> ThemeView {
    if id == SALON {
        return view(SALON, true, salon(), None, None);
    }
    match read_user(themes_dir, id) {
        Ok((t, css)) => view(id, false, t, css, None),
        Err(e) => view(
            SALON,
            true,
            salon(),
            None,
            Some(format!("theme_invalid:{e}")),
        ),
    }
}

/// Salon, then the user's themes with a readable `theme.json`, by id.
pub fn list(themes_dir: &Path) -> Vec<ThemeEntry> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(themes_dir) {
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if let Ok((t, _)) = read_user(themes_dir, &id) {
                out.push(ThemeEntry {
                    id,
                    name: t.name,
                    builtin: false,
                    preview: t.preview.is_some(),
                });
            }
        }
    }
    out.push(ThemeEntry {
        id: SALON.into(),
        name: salon().name,
        builtin: true,
        preview: false,
    });
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn write_theme(dir: &Path, t: &Theme) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(t).map_err(|e| e.to_string())? + "\n";
    let tmp = dir.join("theme.json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, dir.join("theme.json")))
        .map_err(|e| e.to_string())
}

/// A copy of `from` named `name` (its CSS and fonts too); returns the new id.
/// Refusals: `theme_name_invalid`, `theme_invalid:<…>`.
pub fn duplicate(themes_dir: &Path, from: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err("theme_name_invalid".into());
    }
    let (mut t, src_dir) = if from == SALON {
        (salon(), None)
    } else {
        let (t, _) = read_user(themes_dir, from).map_err(|e| format!("theme_invalid:{e}"))?;
        (t, Some(themes_dir.join(from)))
    };
    let base = slug(name);
    let mut id = base.clone();
    let mut n = 2;
    while id == SALON || themes_dir.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    t.name = name.to_string();
    t.author = String::new();
    let dir = themes_dir.join(&id);
    if let Some(src) = src_dir {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(&src)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let f = e.file_name().to_string_lossy().into_owned();
            let ext = Path::new(&f)
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let media = [
                &FONT_EXTENSIONS[..],
                &AUDIO_EXTENSIONS[..],
                &IMAGE_EXTENSIONS[..],
                &VIDEO_EXTENSIONS[..],
            ]
            .iter()
            .any(|l| l.contains(&ext.as_str()));
            if f == "theme.css" || media {
                std::fs::copy(e.path(), dir.join(&f)).map_err(|e| e.to_string())?;
            }
        }
    }
    write_theme(&dir, &t)?;
    Ok(id)
}

/// Changes one value of a user theme (`colors.accent`, `sizes.tile`…).
/// Refusals: `theme_builtin`, `setting_unknown`, `theme_invalid:<path>`.
pub fn set_value(
    themes_dir: &Path,
    id: &str,
    path: &str,
    value: serde_json::Value,
) -> Result<ThemeView, String> {
    if !valid_id(id) {
        return Err("theme_builtin".into());
    }
    let dir = themes_dir.join(id);
    let (t, _) = read_user(themes_dir, id).map_err(|e| format!("theme_invalid:{e}"))?;
    let mut json = serde_json::to_value(&t).map_err(|e| e.to_string())?;
    set_path(&mut json, path, value).map_err(String::from)?;
    let next: Theme = serde_json::from_value(json).map_err(|_| format!("theme_invalid:{path}"))?;
    check(&next, Some(&dir))?;
    write_theme(&dir, &next)?;
    Ok(load(themes_dir, id))
}

/// The folder is renamed `<id>.deleted-<date>` (never erased); Salon cannot be deleted.
pub fn delete(themes_dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("theme_builtin".into());
    }
    let stamp = gu_core::time::stamp();
    std::fs::rename(
        themes_dir.join(id),
        themes_dir.join(format!("{id}.deleted-{stamp}")),
    )
    .map_err(|e| e.to_string())
}

/// A file of the active user theme, for the media protocol.
pub fn file(themes_dir: &Path, id: &str, name: &str) -> Option<PathBuf> {
    if !valid_id(id) || !safe_file(name) {
        return None;
    }
    let p = themes_dir.join(id).join(name);
    p.is_file().then_some(p)
}

/// The preview image of a user theme (not only the active one), for the theme choice.
pub fn preview_file(themes_dir: &Path, id: &str) -> Option<PathBuf> {
    let (t, _) = read_user(themes_dir, id).ok()?;
    file(themes_dir, id, t.preview.as_deref()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn theme_dir_with(files: &[(&str, usize)]) -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("essai");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, len) in files {
            std::fs::write(dir.join(name), vec![0u8; *len]).unwrap();
        }
        (tmp, dir)
    }

    #[test]
    fn file_fields_are_checked() {
        let (_tmp, dir) = theme_dir_with(&[
            ("fond.webm", 10),
            ("clic.ogg", 10),
            ("gros.wav", 1_048_577),
            ("apercu.png", 10),
        ]);
        let ok =
            |j: serde_json::Value| check(&serde_json::from_value::<Theme>(j).unwrap(), Some(&dir));
        assert_eq!(
            ok(json!({
                "backdrop": { "layer": { "file": "fond.webm", "place": "replace", "opacity": 0.8 } },
                "sounds": { "move": "clic.ogg" },
                "preview": "apercu.png"
            })),
            Ok(())
        );
        assert_eq!(
            ok(json!({ "backdrop": { "layer": { "file": "absent.png" } } })),
            Err("theme_invalid:backdrop.layer".into())
        );
        assert_eq!(
            ok(json!({ "backdrop": { "layer": { "file": "clic.ogg" } } })),
            Err("theme_invalid:backdrop.layer".into())
        );
        assert_eq!(
            ok(json!({ "backdrop": { "layer": { "file": "fond.webm", "opacity": 2 } } })),
            Err("theme_invalid:backdrop.layer".into())
        );
        assert_eq!(
            ok(json!({ "sounds": { "boom": "clic.ogg" } })),
            Err("theme_invalid:sounds.boom".into())
        );
        assert_eq!(
            ok(json!({ "sounds": { "move": "gros.wav" } })),
            Err("theme_invalid:sounds.move".into())
        );
        assert_eq!(
            ok(json!({ "sounds": { "move": "../clic.ogg" } })),
            Err("theme_invalid:sounds.move".into())
        );
        assert_eq!(
            ok(json!({ "preview": "clic.ogg" })),
            Err("theme_invalid:preview".into())
        );
    }

    #[test]
    fn duplicate_copies_sounds_layers_and_preview() {
        let (tmp, dir) = theme_dir_with(&[
            ("clic.ogg", 10),
            ("fond.mp4", 10),
            ("apercu.webp", 10),
            ("notes.txt", 10),
        ]);
        std::fs::write(
            dir.join("theme.json"),
            r#"{"sounds":{"move":"clic.ogg"},"backdrop":{"layer":{"file":"fond.mp4"}},"preview":"apercu.webp"}"#,
        )
        .unwrap();
        let id = duplicate(tmp.path(), "essai", "Copie").unwrap();
        let copy = tmp.path().join(&id);
        for f in ["clic.ogg", "fond.mp4", "apercu.webp"] {
            assert!(copy.join(f).is_file(), "{f}");
        }
        assert!(!copy.join("notes.txt").exists());
        assert_eq!(load(tmp.path(), &id).warning, None);
    }

    #[test]
    fn preview_file_and_list() {
        let (tmp, dir) = theme_dir_with(&[("apercu.png", 10)]);
        std::fs::write(
            dir.join("theme.json"),
            r#"{"name":"Essai","preview":"apercu.png"}"#,
        )
        .unwrap();
        assert_eq!(
            preview_file(tmp.path(), "essai"),
            Some(dir.join("apercu.png"))
        );
        assert_eq!(preview_file(tmp.path(), "salon"), None);
        let l = list(tmp.path());
        assert!(l.iter().any(|e| e.id == "essai" && e.preview));
        assert!(l.iter().any(|e| e.id == "salon" && !e.preview));
    }

    #[test]
    fn salon_is_built_in_and_matches_the_defaults() {
        let t: Theme = serde_json::from_str(SALON_JSON).unwrap();
        assert_eq!(t, Theme::default());
        assert_eq!(check(&t, None), Ok(()));
        let tmp = tempfile::tempdir().unwrap();
        let v = load(tmp.path(), "salon");
        assert!(v.builtin && v.warning.is_none());
        assert_eq!(v.vars["--ink"], "#0b0c10");
        assert_eq!(v.vars["--ink-rgb"], "11, 12, 16");
        assert_eq!(v.vars["--glass"], "rgba(42, 44, 54, 0.55)");
        assert!(
            !v.vars.contains_key("--fg-dim"),
            "the greys are the styles'"
        );
        assert_eq!(v.vars["--k-tile"], "1");
        assert_eq!(v.vars["--anchor-base"], "55vh");
        assert!(
            !v.vars.contains_key("--display"),
            "no theme font: the CSS default"
        );
        assert_eq!(
            list(tmp.path()),
            vec![ThemeEntry {
                id: "salon".into(),
                name: "Salon".into(),
                builtin: true,
                preview: false
            }]
        );
    }

    #[test]
    fn colors_and_ids() {
        assert_eq!(rgb("#fff"), Some((255, 255, 255)));
        assert_eq!(rgb("#0b0c10"), Some((11, 12, 16)));
        assert_eq!(rgb("0b0c10"), None);
        assert_eq!(rgb("#+b0c10"), None);
        assert_eq!(slug("Mon thème  Bleu!"), "mon-theme-bleu");
        assert_eq!(slug("…"), "theme");
    }

    #[test]
    fn duplicate_change_and_delete() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let id = duplicate(d, "salon", "Mon thème").unwrap();
        assert_eq!(id, "mon-theme");
        assert_eq!(duplicate(d, "salon", "Mon thème").unwrap(), "mon-theme-2");
        assert_eq!(
            duplicate(d, "salon", "  ").unwrap_err(),
            "theme_name_invalid"
        );
        let v = set_value(d, &id, "colors.accent", json!("#ff8800")).unwrap();
        assert_eq!((v.name.as_str(), v.builtin), ("Mon thème", false));
        assert_eq!(v.vars["--accent"], "#ff8800");
        assert_eq!(
            set_value(d, &id, "colors.accent", json!("orange")).unwrap_err(),
            "theme_invalid:colors.accent"
        );
        assert_eq!(
            set_value(d, &id, "sizes.tile", json!(500)).unwrap_err(),
            "theme_invalid:sizes.tile"
        );
        assert_eq!(
            set_value(d, &id, "nope", json!(1)).unwrap_err(),
            "setting_unknown"
        );
        assert_eq!(
            set_value(d, "salon", "radius", json!(50)).unwrap_err(),
            "theme_builtin"
        );
        std::fs::write(
            d.join(&id).join("theme.css"),
            ".tile { outline: 1px solid red; }",
        )
        .unwrap();
        std::fs::write(d.join(&id).join("Titre.woff2"), b"font").unwrap();
        set_value(
            d,
            &id,
            "fonts.display",
            json!({"family": "Titre", "file": "Titre.woff2"}),
        )
        .unwrap();
        let copy = duplicate(d, &id, "Copie").unwrap();
        let v = load(d, &copy);
        assert!(v.css.unwrap().contains("outline"), "the CSS is copied");
        assert_eq!(
            v.fonts,
            vec![FontFace {
                family: "Titre".into(),
                file: "Titre.woff2".into()
            }]
        );
        assert!(v.vars["--display"].starts_with("\"Titre\""));
        assert_eq!(
            file(d, &copy, "Titre.woff2"),
            Some(d.join(&copy).join("Titre.woff2"))
        );
        assert_eq!(file(d, &copy, "../mon-theme/theme.json"), None);
        assert_eq!(file(d, "salon", "Titre.woff2"), None);
        let names: Vec<String> = list(d).into_iter().map(|e| e.id).collect();
        assert_eq!(names, vec!["copie", "mon-theme", "mon-theme-2", "salon"]);
        delete(d, &copy).unwrap();
        assert!(!list(d).iter().any(|e| e.id == "copie"));
        assert_eq!(delete(d, "salon").unwrap_err(), "theme_builtin");
    }

    #[test]
    fn a_broken_theme_falls_back_to_salon() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("casse");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("theme.json"), r#"{"colors":{"accent":"rouge"}}"#).unwrap();
        let v = load(tmp.path(), "casse");
        assert_eq!(v.id, "salon");
        assert!(v.warning.unwrap().contains("casse"));
        let v = load(tmp.path(), "absent");
        assert_eq!(v.id, "salon");
        assert!(v.warning.is_some());
    }

    /// Salon's variables as they were before the theme extension work: never edit these lines.
    /// (The two greys left for `salon.css`, with the same values.)
    const SALON_VARS: [(&str, &str); 17] = [
        ("--ink", "#0b0c10"),
        ("--ink-rgb", "11, 12, 16"),
        ("--ink-2", "#15171d"),
        ("--glass", "rgba(42, 44, 54, 0.55)"),
        ("--fg", "#f4f5f7"),
        ("--fg-rgb", "244, 245, 247"),
        ("--glass-hi", "rgba(244, 245, 247, .16)"),
        ("--accent", "#f4f5f7"),
        ("--on-accent", "#0b0c10"),
        ("--heart", "#ff5a6e"),
        ("--k-tile", "1"),
        ("--k-poster", "1"),
        ("--k-sys", "1"),
        ("--rk", "1"),
        ("--bg-blur", "18px"),
        ("--bg-dim", "0.75"),
        ("--anchor-base", "55vh"),
    ];

    #[test]
    fn salon_variables_do_not_change() {
        let v = css_vars(&salon());
        for (k, want) in SALON_VARS {
            assert_eq!(v.get(k).map(String::as_str), Some(want), "{k}");
        }
    }

    #[test]
    fn new_fields_default_to_salon() {
        let v = css_vars(&salon());
        for (k, want) in [
            ("--focus-scale", "1.1"),
            ("--focus-tilt", "1"),
            ("--focus-glow", "transparent"),
            ("--focus-glow-size", "0px"),
            ("--focus-outline", "0px"),
            ("--focus-shadow", "0.6"),
            ("--focus-anim", "none"),
            ("--bg-lift", "0"),
        ] {
            assert_eq!(v.get(k).map(String::as_str), Some(want), "{k}");
        }
        let t = salon();
        assert_eq!(t.layout, "rows");
        assert_eq!(t.text_on_image, TextOnImage::Theme);
        assert!(t.accents.is_empty());
    }

    #[test]
    fn focus_and_veil_values() {
        let t: Theme = serde_json::from_value(json!({
            "focus": { "scale": 120, "tilt": false, "bounce": true, "glow": "#ff00ff", "glowSize": 30, "outline": 2, "shadow": 0.2 },
            "backdrop": { "lift": 0.4 },
            "textOnImage": "auto",
            "accents": { "snes": "#7b5cff" }
        }))
        .unwrap();
        assert_eq!(check(&t, None), Ok(()));
        let v = css_vars(&t);
        assert_eq!(v["--focus-scale"], "1.2");
        assert_eq!(v["--focus-tilt"], "0");
        assert_eq!(v["--focus-glow"], "#ff00ff");
        assert_eq!(v["--focus-glow-size"], "30px");
        assert_eq!(v["--focus-outline"], "2px");
        assert_eq!(v["--focus-shadow"], "0.2");
        assert!(v["--focus-anim"].starts_with("gu-bounce "));
        assert_eq!(v["--bg-lift"], "0.4");
    }

    #[test]
    fn new_fields_are_checked() {
        let bad = |j: serde_json::Value| check(&serde_json::from_value::<Theme>(j).unwrap(), None);
        assert_eq!(
            bad(json!({ "layout": "xmb" })),
            Err("theme_invalid:layout".into())
        );
        assert_eq!(
            bad(json!({ "focus": { "scale": 140 } })),
            Err("theme_invalid:focus.scale".into())
        );
        assert_eq!(
            bad(json!({ "focus": { "glow": "rose" } })),
            Err("theme_invalid:focus.glow".into())
        );
        assert_eq!(
            bad(json!({ "focus": { "glowSize": 61 } })),
            Err("theme_invalid:focus.glowSize".into())
        );
        assert_eq!(
            bad(json!({ "focus": { "outline": 9 } })),
            Err("theme_invalid:focus.outline".into())
        );
        assert_eq!(
            bad(json!({ "focus": { "shadow": 1.5 } })),
            Err("theme_invalid:focus.shadow".into())
        );
        assert_eq!(
            bad(json!({ "backdrop": { "lift": -0.1 } })),
            Err("theme_invalid:backdrop.lift".into())
        );
        assert_eq!(
            bad(json!({ "accents": { "snes": "violet" } })),
            Err("theme_invalid:accents.snes".into())
        );
    }
}
