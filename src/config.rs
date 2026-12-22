use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::UNIX_EPOCH};

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct FontCfg {
    pub family: String,
    pub size: f32,
    pub line_height: f32,
    pub bold_as_bright: bool,
    pub auto_fit: bool,
    pub min_size: f32,
    pub fit_columns: u16,
    pub fit_rows: u16,
}
impl Default for FontCfg {
    fn default() -> Self {
        Self { family: "monospace".into(), size: 12.0, line_height: 1.0, bold_as_bright: true,
            auto_fit: true, min_size: 6.0, fit_columns: 80, fit_rows: 18 }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct WindowCfg {
    pub opacity: f32,
    pub blur: bool,
    pub blur_strength: f32,
    pub padding: u32,
    pub columns: u16,
    pub rows: u16,
    pub decorations: bool,
}
impl Default for WindowCfg {
    fn default() -> Self {
        Self { opacity: 0.85, blur: true, blur_strength: 1.0, padding: 10, columns: 110, rows: 30, decorations: true }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct CursorCfg {
    /// "block", "beam" ou "underline"
    pub style: String,
}
impl Default for CursorCfg {
    fn default() -> Self {
        Self { style: "block".into() }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Keys {
    pub font_increase: String,
    pub font_decrease: String,
    pub font_reset: String,
    pub split_vertical: String,
    pub split_horizontal: String,
    pub close_pane: String,
    pub focus_left: String,
    pub focus_right: String,
    pub focus_up: String,
    pub focus_down: String,
    pub resize_left: String,
    pub resize_right: String,
    pub resize_up: String,
    pub resize_down: String,
    pub copy: String,
    pub paste: String,
    pub appearance: String,
    pub new_tab: String,
    pub close_tab: String,
    pub next_tab: String,
    pub previous_tab: String,
}
impl Default for Keys {
    fn default() -> Self {
        let k = |s: &str| s.to_string();
        Self {
            font_increase: k("ctrl+equal"),
            font_decrease: k("ctrl+-"),
            font_reset: k("ctrl+0"),
            split_vertical: k("ctrl+shift+f"),
            split_horizontal: k("ctrl+shift+g"),
            close_pane: k("ctrl+shift+w"),
            focus_left: k("ctrl+shift+left"),
            focus_right: k("ctrl+shift+right"),
            focus_up: k("ctrl+shift+up"),
            focus_down: k("ctrl+shift+down"),
            resize_left: k("ctrl+alt+left"),
            resize_right: k("ctrl+alt+right"),
            resize_up: k("ctrl+alt+up"),
            resize_down: k("ctrl+alt+down"),
            copy: k("ctrl+shift+c"),
            paste: k("ctrl+shift+v"),
            appearance: k("ctrl+shift+p"),
            new_tab: k("ctrl+shift+t"),
            close_tab: k("ctrl+shift+q"),
            next_tab: k("ctrl+pagedown"),
            previous_tab: k("ctrl+pageup"),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub shell: Option<String>,
    pub scrollback: usize,
    pub font: FontCfg,
    pub window: WindowCfg,
    pub cursor: CursorCfg,
    pub keybindings: Keys,
    /// Verdadeiro depois que Kyot perguntou uma vez se deve virar o terminal padrão.
    pub setup_done: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "classic".into(),
            shell: None,
            scrollback: 10000,
            font: FontCfg::default(),
            window: WindowCfg::default(),
            cursor: CursorCfg::default(),
            keybindings: Keys::default(),
            setup_done: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub foreground: String,
    pub background: String,
    pub cursor: String,
    pub selection_background: String,
    /// vazio = mantém a cor do texto
    pub selection_foreground: String,
    /// Opacidade da camada de seleção; ausente mantém temas antigos opacos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_opacity: Option<f32>,
    pub normal: Vec<String>,
    pub bright: Vec<String>,
    /// Quando presente, sobrepõe `window.opacity` do config.json.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// Quando presente, sobrepõe `window.blur` do config.json.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<bool>,
    /// Quando presente, sobrepõe `window.blur_strength` (0.0 a 1.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur_strength: Option<f32>,
}
impl Default for Theme {
    fn default() -> Self {
        builtin_themes().remove(0)
    }
}

fn t(name: &str, bg: &str, fg: &str, cur: &str, sel: &str, n: [&str; 8], b: [&str; 8]) -> Theme {
    Theme {
        name: name.into(),
        foreground: fg.into(),
        background: bg.into(),
        cursor: cur.into(),
        selection_background: sel.into(),
        selection_foreground: String::new(),
        selection_opacity: if name == "classic" { Some(0.3) } else { None },
        normal: n.iter().map(|s| s.to_string()).collect(),
        bright: b.iter().map(|s| s.to_string()).collect(),
        opacity: None,
        blur: None,
        blur_strength: None,
    }
}

pub fn builtin_themes() -> Vec<Theme> {
    vec![
        t("classic", "#000000", "#e5e5e5", "#e5e5e5", "#ffffff",
          ["#000000", "#cd0000", "#00cd00", "#cdcd00", "#2c5cff", "#cd00cd", "#00cdcd", "#e5e5e5"],
          ["#7f7f7f", "#ff0000", "#00ff00", "#ffff00", "#5c7cff", "#ff00ff", "#00ffff", "#ffffff"]),
        t("dracula", "#282a36", "#f8f8f2", "#f8f8f2", "#44475a",
          ["#21222c", "#ff5555", "#50fa7b", "#f1fa8c", "#bd93f9", "#ff79c6", "#8be9fd", "#f8f8f2"],
          ["#6272a4", "#ff6e6e", "#69ff94", "#ffffa5", "#d6acff", "#ff92df", "#a4ffff", "#ffffff"]),
        t("tokyo-night", "#1a1b26", "#c0caf5", "#c0caf5", "#33467c",
          ["#15161e", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#a9b1d6"],
          ["#414868", "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#c0caf5"]),
        t("catppuccin-mocha", "#1e1e2e", "#cdd6f4", "#f5e0dc", "#585b70",
          ["#45475a", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#bac2de"],
          ["#585b70", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#a6adc8"]),
        t("catppuccin-latte", "#eff1f5", "#4c4f69", "#dc8a78", "#bcc0cc",
          ["#5c5f77", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#acb0be"],
          ["#6c6f85", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#bcc0cc"]),
        t("gruvbox-dark", "#282828", "#ebdbb2", "#ebdbb2", "#504945",
          ["#282828", "#cc241d", "#98971a", "#d79921", "#458588", "#b16286", "#689d6a", "#a89984"],
          ["#928374", "#fb4934", "#b8bb26", "#fabd2f", "#83a598", "#d3869b", "#8ec07c", "#ebdbb2"]),
        t("nord", "#2e3440", "#d8dee9", "#d8dee9", "#434c5e",
          ["#3b4252", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0"],
          ["#4c566a", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#eceff4"]),
        t("one-dark", "#282c34", "#abb2bf", "#528bff", "#3e4451",
          ["#282c34", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#abb2bf"],
          ["#5c6370", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#ffffff"]),
        t("solarized-dark", "#002b36", "#839496", "#93a1a1", "#073642",
          ["#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5"],
          ["#002b36", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3"]),
        t("solarized-light", "#fdf6e3", "#657b83", "#586e75", "#eee8d5",
          ["#073642", "#dc322f", "#859900", "#b58900", "#268bd2", "#d33682", "#2aa198", "#eee8d5"],
          ["#002b36", "#cb4b16", "#586e75", "#657b83", "#839496", "#6c71c4", "#93a1a1", "#fdf6e3"]),
        t("monokai", "#272822", "#f8f8f2", "#f8f8f0", "#49483e",
          ["#272822", "#f92672", "#a6e22e", "#f4bf75", "#66d9ef", "#ae81ff", "#a1efe4", "#f8f8f2"],
          ["#75715e", "#f92672", "#a6e22e", "#f4bf75", "#66d9ef", "#ae81ff", "#a1efe4", "#f9f8f5"]),
    ]
}

/// Text-only UI highlights cannot carry per-cell alpha, so blend their
/// background while retaining the theme's foreground color.
pub fn selection_highlight_background(theme: &Theme) -> [u8; 3] {
    let base = hex(&theme.background);
    let selected = hex(&theme.selection_background);
    let opacity = theme.selection_opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (base[i] as f32 * (1.0 - opacity) + selected[i] as f32 * opacity).round() as u8)
}

pub fn hex(s: &str) -> [u8; 3] {
    let h = s.trim().trim_start_matches('#');
    let p = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    match h.len() {
        6 => match (p(0, 2), p(2, 2), p(4, 2)) {
            (Some(r), Some(g), Some(b)) => [r, g, b],
            _ => [128, 128, 128],
        },
        3 => match (p(0, 1), p(1, 1), p(2, 1)) {
            (Some(r), Some(g), Some(b)) => [r * 17, g * 17, b * 17],
            _ => [128, 128, 128],
        },
        _ => [128, 128, 128],
    }
}

fn builtin_theme(name: &str) -> Theme {
    builtin_themes().into_iter().find(|theme| theme.name == name).unwrap_or_default()
}

pub fn dir() -> PathBuf {
    let base = crate::terminal_setup::config_home();
    base.join("kyot")
}

fn config_path() -> PathBuf {
    dir().join("config.json")
}
fn theme_path(name: &str) -> PathBuf {
    let name = name.trim();
    let name = name.strip_suffix(".json").unwrap_or(name);
    dir().join("themes").join(format!("{name}.json"))
}

/// Nomes relativos dentro de `themes/`, sem `.json`, incluindo subpastas (packs).
pub fn theme_names() -> Vec<String> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.extension().is_some_and(|e| e == "json") {
                if let Ok(rel) = path.strip_prefix(root) {
                    if let Some(name) = rel.to_string_lossy().strip_suffix(".json") {
                        out.push(name.replace('\\', "/"));
                    }
                }
            }
        }
    }
    let root = dir().join("themes");
    let mut names = vec![];
    walk(&root, &root, &mut names);
    names.sort();
    names.dedup();
    names
}

fn ensure_defaults() {
    let d = dir();
    let _ = fs::create_dir_all(d.join("themes"));
    if !config_path().exists() {
        if let Ok(s) = serde_json::to_string_pretty(&Config::default()) {
            let _ = fs::write(config_path(), s);
        }
    }
    for th in builtin_themes() {
        let p = theme_path(&th.name);
        if !p.exists() {
            if let Ok(s) = serde_json::to_string_pretty(&th) {
                let _ = fs::write(p, s);
            }
        }
    }
}

pub fn load_theme(name: &str) -> Theme {
    match fs::read_to_string(theme_path(name)) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
            eprintln!("kyot: erro no tema '{}': {e}", name);
            Theme::default()
        }),
        Err(_) => builtin_theme(name),
    }
}

pub fn load() -> (Config, Theme) {
    ensure_defaults();
    let cfg: Config = match fs::read_to_string(config_path()) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
            eprintln!("kyot: erro em config.json: {e}");
            Config::default()
        }),
        Err(_) => Config::default(),
    };
    // completa o config.json com opções novas (sem mexer nos valores do usuário)
    if let Ok(txt) = fs::read_to_string(config_path()) {
        if serde_json::from_str::<Config>(&txt).is_ok() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if v != serde_json::to_value(&cfg).unwrap_or(serde_json::Value::Null) {
                    save(&cfg);
                }
            }
        }
    }
    let theme = load_theme(&cfg.theme);
    (cfg, theme)
}

/// Grava opacidade/blur no próprio tema, para o tema controlar a aparência.
pub fn save_theme_appearance(name: &str, opacity: f32, blur: bool, blur_strength: f32) {
    let path = theme_path(name);
    let Ok(txt) = fs::read_to_string(&path) else { return };
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&txt) else { return };
    let Some(obj) = value.as_object_mut() else { return };
    obj.insert("opacity".into(), serde_json::json!(opacity));
    obj.insert("blur".into(), serde_json::json!(blur));
    obj.insert("blur_strength".into(), serde_json::json!(blur_strength));
    if let Ok(s) = serde_json::to_string_pretty(&value) {
        let _ = fs::write(path, s);
    }
}

pub fn save(cfg: &Config) {
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(config_path(), s);
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn english_classic_is_the_default() {
        assert_eq!(Config::default().theme, "classic");
        assert_eq!(Theme::default().name, "classic");
        assert_eq!(Theme::default().selection_background, "#ffffff");
        assert_eq!(Theme::default().selection_foreground, "");
        assert_eq!(Theme::default().selection_opacity, Some(0.3));
    }

    #[test]
    fn downloadable_builtin_themes_match_runtime_defaults() {
        for theme in builtin_themes() {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("themes/builtin")
                .join(format!("{}.json", theme.name));
            let text = fs::read_to_string(&path).unwrap_or_else(|e|
                panic!("{}: {e}; run scripts/export-builtin-themes.py", path.display()));
            let exported: Theme = serde_json::from_str(&text).unwrap();
            assert_eq!(serde_json::to_value(&exported).unwrap(),
                serde_json::to_value(&theme).unwrap(), "{}", theme.name);
        }
    }

    #[test]
    fn theme_names_are_english_and_standard() {
        let mut names: Vec<_> = builtin_themes().into_iter().map(|theme| theme.name).collect();
        names.sort();
        assert_eq!(names, [
            "catppuccin-latte", "catppuccin-mocha", "classic", "dracula", "gruvbox-dark",
            "monokai", "nord", "one-dark", "solarized-dark", "solarized-light", "tokyo-night",
        ]);
        assert!(names.iter().all(|n| !n.contains("kyot")));
    }

    #[test]
    fn builtin_themes_have_complete_valid_palettes() {
        for theme in builtin_themes() {
            assert_eq!(theme.normal.len(), 8, "{}", theme.name);
            assert_eq!(theme.bright.len(), 8, "{}", theme.name);
            for c in [&theme.background, &theme.foreground, &theme.cursor, &theme.selection_background]
                .into_iter().chain(theme.normal.iter()).chain(theme.bright.iter())
            {
                assert!(c.starts_with('#') && c.len() == 7 && c[1..].chars().all(|ch| ch.is_ascii_hexdigit()),
                    "cor inválida em {}: {c}", theme.name);
            }
        }
    }

    #[test]
    fn theme_packs_use_a_relative_path_without_the_json_extension() {
        assert!(theme_path("my-pack/carbon-dark").ends_with(
            PathBuf::from("themes").join("my-pack").join("carbon-dark.json")));
        assert!(theme_path("classic.json").ends_with(
            PathBuf::from("themes").join("classic.json")));
    }

    #[test]
    fn first_run_terminal_setup_flag_defaults_to_false() {
        let old: Config = serde_json::from_str(r#"{"theme":"classic"}"#).unwrap();
        assert!(!old.setup_done);
        let done: Config = serde_json::from_str(r#"{"setup_done":true}"#).unwrap();
        assert!(done.setup_done);
    }

    #[test]
    fn selection_opacity_is_explicit_and_old_themes_remain_opaque() {
        let old: Theme = serde_json::from_str(r##"{"name":"custom","selection_background":"#ffffff"}"##).unwrap();
        assert_eq!(old.selection_opacity, None);
        let layer: Theme = serde_json::from_str(r##"{"selection_opacity":0.3}"##).unwrap();
        assert_eq!(layer.selection_opacity, Some(0.3));
    }

    #[test]
    fn themes_can_override_opacity_and_blur() {
        let theme: Theme = serde_json::from_str(r##"{"name":"x","opacity":0.6,"blur":false,"blur_strength":0.5}"##).unwrap();
        assert_eq!(theme.opacity, Some(0.6));
        assert_eq!(theme.blur, Some(false));
        assert_eq!(theme.blur_strength, Some(0.5));
        let plain: Theme = serde_json::from_str(r#"{"name":"x"}"#).unwrap();
        assert_eq!(plain.opacity, None);
        assert_eq!(plain.blur, None);
        assert_eq!(plain.blur_strength, None);
        assert_eq!(WindowCfg::default().blur_strength, 1.0);
    }
}

/// Muda quando config.json ou o tema ativo é editado (usado pro hot-reload).
pub fn stamp() -> u128 {
    let m = |p: PathBuf| {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    };
    let name = fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Config>(&s).ok())
        .map(|c| c.theme)
        .unwrap_or_default();
    m(config_path()).wrapping_add(m(theme_path(&name)).wrapping_mul(31))
}
