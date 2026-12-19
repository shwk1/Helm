use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Win98 Light",
            Self::Dark => "Win98 Dark",
        }
    }
}

/// Paleta Neo-Win98 alineada con `Win98Classic` (Light) y `Win98Dark` (Dark) de Plasma 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub mode: ThemeMode,
    pub ok: Color,
    pub err: Color,
    pub primary: Color,
    pub warn: Color,
    pub accent: Color,
    pub muted: Color,
    pub border: Color,
    pub highlight_bg: Color,
    /// Fondo general de ventana / chrome (`#c0c0c0` / `#2b2b2b`).
    pub bg: Color,
    /// Superficie secundaria de chrome (`#d4d0c8` / `#363636`).
    pub window_alt: Color,
    /// Fondo de paneles de contenido y listas (`#ffffff` / `#1c1c1c`).
    pub view_bg: Color,
    /// Barra de título Win98 (`#000080 → #1084d0`).
    pub title_bg: Color,
    pub title_bg_end: Color,
    pub on_accent: Color,
    pub fg: Color,
}

pub const WIN98_LIGHT: Theme = Theme {
    name: "Win98 Light",
    mode: ThemeMode::Light,
    ok: Color::Rgb(0, 128, 0),               // #008000
    err: Color::Rgb(192, 0, 0),              // #c00000
    primary: Color::Rgb(0, 0, 128),          // #000080
    warn: Color::Rgb(128, 128, 0),           // #808000
    accent: Color::Rgb(0, 128, 128),         // #008080 (Classic Teal)
    muted: Color::Rgb(80, 80, 80),           // #505050 (alto contraste sobre #ffffff y #c0c0c0)
    border: Color::Rgb(128, 128, 128),       // #808080
    highlight_bg: Color::Rgb(0, 0, 128),     // #000080 (azul marino clásico Win98)
    bg: Color::Rgb(192, 192, 192),           // #c0c0c0
    window_alt: Color::Rgb(212, 208, 200),   // #d4d0c8
    view_bg: Color::Rgb(255, 255, 255),      // #ffffff
    title_bg: Color::Rgb(0, 0, 128),         // #000080
    title_bg_end: Color::Rgb(16, 132, 208),  // #1084d0
    on_accent: Color::Rgb(255, 255, 255),    // #ffffff
    fg: Color::Rgb(0, 0, 0),                 // #000000
};

pub const WIN98_DARK: Theme = Theme {
    name: "Win98 Dark",
    mode: ThemeMode::Dark,
    ok: Color::Rgb(110, 215, 120),           // #6ed778
    err: Color::Rgb(255, 110, 110),          // #ff6e6e
    primary: Color::Rgb(110, 185, 255),      // #6eb9ff
    warn: Color::Rgb(230, 195, 90),          // #e6c35a
    accent: Color::Rgb(16, 132, 208),        // #1084d0
    muted: Color::Rgb(150, 150, 150),        // #969696
    border: Color::Rgb(85, 85, 85),          // #555555
    highlight_bg: Color::Rgb(0, 0, 128),     // #000080 (selección clásica Win98)
    bg: Color::Rgb(43, 43, 43),              // #2b2b2b
    window_alt: Color::Rgb(54, 54, 54),      // #363636
    view_bg: Color::Rgb(28, 28, 28),         // #1c1c1c
    title_bg: Color::Rgb(0, 0, 128),         // #000080
    title_bg_end: Color::Rgb(16, 132, 208),  // #1084d0
    on_accent: Color::Rgb(255, 255, 255),    // #ffffff
    fg: Color::Rgb(230, 230, 230),           // #e6e6e6
};

impl Theme {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => WIN98_LIGHT,
            ThemeMode::Dark => WIN98_DARK,
        }
    }
}

/// Ruta estándar de `kdeglobals` respetando `XDG_CONFIG_HOME`.
pub fn default_kdeglobals_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg).join("kdeglobals");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/kdeglobals")
}

/// Tsui palette from `config.toml`; missing/malformed keys keep the graphite defaults.
/// `surface_active` defaults to `surface` and `shadow` to `highlight` (no upstream default).
fn parse_tsui_theme(content: &str) -> Theme {
    let hex = |s: &str| {
        let h = s.strip_prefix('#').filter(|h| h.len() == 6)?;
        let n = u32::from_str_radix(h, 16).ok()?;
        Some((n >> 16 & 255, n >> 8 & 255, n & 255))
    };
    // bg, surface, surface_active, accent, text, text_dim, highlight, shadow
    let mut p: [(u32, u32, u32); 8] = [
        (0x0F, 0x11, 0x15), (0x16, 0x19, 0x20), (0x16, 0x19, 0x20), (0x7A, 0xA2, 0xF7),
        (0xE6, 0xE9, 0xEF), (0x8B, 0x92, 0xA5), (0x3A, 0x41, 0x52), (0x3A, 0x41, 0x52),
    ];
    let keys = ["bg", "surface", "surface_active", "accent", "text", "text_dim", "highlight", "shadow"];
    let mut set = [false; 8];
    for line in content.lines().map(str::trim) {
        if line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
        if let (Some(i), Some(c)) = (keys.iter().position(|&x| x == k.trim()), hex(v)) {
            (p[i], set[i]) = (c, true);
        }
    }
    if !set[2] {
        p[2] = p[1];
    }
    if !set[7] {
        p[7] = p[6];
    }
    let c = |i: usize| Color::Rgb(p[i].0 as u8, p[i].1 as u8, p[i].2 as u8);
    let lum = (p[0].0 * 299 + p[0].1 * 587 + p[0].2 * 114) / 1000;
    let mode = if lum < 128 { ThemeMode::Dark } else { ThemeMode::Light };
    Theme {
        name: "Tsui",
        bg: c(1),
        view_bg: c(0),
        window_alt: c(2),
        title_bg: c(2),
        title_bg_end: c(2),
        accent: c(3),
        primary: c(3),
        fg: c(4),
        muted: c(5),
        highlight_bg: c(6),
        border: c(7),
        on_accent: c(0),
        ..Theme::for_mode(mode)
    }
}

/// Tsui wins when its socket exists, or when its config exists and KDE is not running.
/// Otherwise `None`, so the KDE path stays untouched.
fn tsui_theme(sock: bool, cfg: Option<&str>, kde: bool) -> Option<Theme> {
    (sock || (cfg.is_some() && !kde)).then(|| parse_tsui_theme(cfg.unwrap_or("")))
}

fn tsui_config_path() -> PathBuf {
    default_kdeglobals_path().with_file_name("tsui").join("config.toml")
}

fn tsui_sock_exists() -> bool {
    let run = std::env::var("XDG_RUNTIME_DIR").ok().filter(|d| !d.is_empty()).map(PathBuf::from).or_else(|| {
        let uid = fs::metadata("/proc/self").ok()?.uid(); // std-only UID lookup
        Some(PathBuf::from(format!("/run/user/{uid}")))
    });
    run.is_some_and(|d| d.join("tsui.sock").exists())
}

pub fn detect_tsui_theme() -> Option<Theme> {
    let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_ascii_uppercase().contains("KDE"));
    let cfg = fs::read_to_string(tsui_config_path()).ok();
    tsui_theme(tsui_sock_exists(), cfg.as_deref(), kde)
}

/// Detecta Light/Dark a partir de `kdeglobals`.
/// Prioriza la luminancia de `[Colors:Window] BackgroundNormal=R,G,B` porque
/// `plasma-apply-lookandfeel` a veces omite `[General] ColorScheme`.
pub fn parse_kdeglobals_mode(content: &str) -> Option<ThemeMode> {
    let mut section = "";
    let mut window_bg_mode: Option<ThemeMode> = None;
    let mut look_and_feel_mode: Option<ThemeMode> = None;
    let mut color_scheme_mode: Option<ThemeMode> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();

        match (section, key) {
            ("Colors:Window", "BackgroundNormal") => {
                if let Some((r, g, b)) = parse_rgb_triplet(val) {
                    let lum = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
                    window_bg_mode = Some(if lum < 128 { ThemeMode::Dark } else { ThemeMode::Light });
                }
            }
            ("KDE", "LookAndFeelPackage") => {
                look_and_feel_mode = infer_mode_from_name(val);
            }
            ("General", "ColorScheme") => {
                color_scheme_mode = infer_mode_from_name(val);
            }
            _ => {}
        }
    }

    window_bg_mode.or(look_and_feel_mode).or(color_scheme_mode)
}

fn parse_rgb_triplet(s: &str) -> Option<(u8, u8, u8)> {
    let mut parts = s.split(',').map(|p| p.trim().parse::<u8>().ok());
    let r = parts.next()??;
    let g = parts.next()??;
    let b = parts.next()??;
    if parts.next().is_some() {
        return None;
    }
    Some((r, g, b))
}

fn infer_mode_from_name(name: &str) -> Option<ThemeMode> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("dark") {
        Some(ThemeMode::Dark)
    } else if lower.contains("light") || lower.contains("classic") {
        Some(ThemeMode::Light)
    } else {
        None
    }
}

pub fn detect_mode_from_path(path: &Path) -> ThemeMode {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| parse_kdeglobals_mode(&raw))
        .unwrap_or(ThemeMode::Dark)
}

/// Observa cambios en `kdeglobals` por `(mtime, len)` sin dependencias adicionales.
#[derive(Debug, Clone)]
pub struct ThemeWatcher {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    mode: ThemeMode,
    tsui: Option<Theme>,
    tsui_stamp: TsuiStamp,
}

type TsuiStamp = (Option<(SystemTime, u64)>, bool);

fn tsui_stamp() -> TsuiStamp {
    (file_stamp(&tsui_config_path()), tsui_sock_exists())
}

impl ThemeWatcher {
    pub fn new(path: PathBuf) -> Self {
        let stamp = file_stamp(&path);
        let mode = detect_mode_from_path(&path);
        Self { path, stamp, mode, tsui: detect_tsui_theme(), tsui_stamp: tsui_stamp() }
    }

    pub fn mode(&self) -> ThemeMode {
        self.mode
    }

    /// Explicit mode override: drops any Tsui palette.
    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
        self.tsui = None;
    }

    /// Active theme: Tsui palette when detected, else the Win98 theme for the KDE mode.
    pub fn theme(&self) -> Theme {
        self.tsui.unwrap_or_else(|| Theme::for_mode(self.mode))
    }

    pub fn refresh(&mut self) -> bool {
        let next_tsui = tsui_stamp();
        let tsui_changed = next_tsui != self.tsui_stamp;
        if tsui_changed {
            self.tsui_stamp = next_tsui;
            self.tsui = detect_tsui_theme();
        }
        let next_stamp = file_stamp(&self.path);
        if next_stamp == self.stamp {
            return tsui_changed;
        }
        self.stamp = next_stamp;
        let next_mode = detect_mode_from_path(&self.path);
        if next_mode != self.mode {
            self.mode = next_mode;
            true
        } else {
            tsui_changed
        }
    }
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?;
    Some((mtime, meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win98_palettes_match_design_system() {
        assert_eq!(WIN98_LIGHT.name, "Win98 Light");
        assert_eq!(WIN98_LIGHT.bg, Color::Rgb(192, 192, 192));
        assert_eq!(WIN98_LIGHT.view_bg, Color::Rgb(255, 255, 255));
        assert_eq!(WIN98_LIGHT.fg, Color::Rgb(0, 0, 0));
        assert_eq!(WIN98_LIGHT.title_bg, Color::Rgb(0, 0, 128));

        assert_eq!(WIN98_DARK.name, "Win98 Dark");
        assert_eq!(WIN98_DARK.bg, Color::Rgb(43, 43, 43));
        assert_eq!(WIN98_DARK.view_bg, Color::Rgb(28, 28, 28));
        assert_eq!(WIN98_DARK.fg, Color::Rgb(230, 230, 230));
        assert_eq!(WIN98_DARK.title_bg, Color::Rgb(0, 0, 128));
    }

    #[test]
    fn parses_kdeglobals_luminance_and_fallbacks() {
        let dark = "[Colors:Window]\nBackgroundNormal=43,43,43\n[KDE]\nLookAndFeelPackage=org.nixos.neowin98.dark\n";
        assert_eq!(parse_kdeglobals_mode(dark), Some(ThemeMode::Dark));

        let light = "[Colors:Window]\nBackgroundNormal=192,192,192\n[KDE]\nLookAndFeelPackage=org.nixos.neowin98.light\n";
        assert_eq!(parse_kdeglobals_mode(light), Some(ThemeMode::Light));

        let laf_only = "[KDE]\nLookAndFeelPackage=org.nixos.neowin98.light\n";
        assert_eq!(parse_kdeglobals_mode(laf_only), Some(ThemeMode::Light));

        let scheme_only = "[General]\nColorScheme=Win98Classic\n";
        assert_eq!(parse_kdeglobals_mode(scheme_only), Some(ThemeMode::Light));
    }

    #[test]
    fn watcher_detects_live_light_dark_switch() {
        let dir = std::env::temp_dir().join(format!("helm_theme_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("kdeglobals");
        fs::write(&path, "[Colors:Window]\nBackgroundNormal=43,43,43\n").unwrap();

        let mut watcher = ThemeWatcher::new(path.clone());
        assert_eq!(watcher.mode(), ThemeMode::Dark);
        assert!(!watcher.refresh());

        fs::write(&path, "[Colors:Window]\nBackgroundNormal=192,192,192\n").unwrap();
        assert!(watcher.refresh());
        assert_eq!(watcher.mode(), ThemeMode::Light);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tsui_config_parsing() {
        let cfg = "# comment\n[palette]\nbg = \"#101010\"\nsurface='#202020'\naccent = #FF0000\ntext = #zzzzzz\ntext_dim = #12345\nnonsense\n= #000000\nhighlight = #303030\nshadow = #404040\nsurface_active = #505050\n";
        let t = parse_tsui_theme(cfg);
        assert_eq!(t.name, "Tsui");
        assert_eq!(t.view_bg, Color::Rgb(0x10, 0x10, 0x10));
        assert_eq!(t.bg, Color::Rgb(0x20, 0x20, 0x20));
        assert_eq!(t.accent, Color::Rgb(255, 0, 0));
        assert_eq!(t.fg, Color::Rgb(0xE6, 0xE9, 0xEF), "malformed text keeps default");
        assert_eq!(t.muted, Color::Rgb(0x8B, 0x92, 0xA5), "short hex keeps default");
        assert_eq!(t.highlight_bg, Color::Rgb(0x30, 0x30, 0x30));
        assert_eq!(t.border, Color::Rgb(0x40, 0x40, 0x40));
        assert_eq!(t.window_alt, Color::Rgb(0x50, 0x50, 0x50));
        assert_eq!(t.mode, ThemeMode::Dark);
        assert_eq!(parse_tsui_theme("bg = #ffffff").mode, ThemeMode::Light);
    }

    #[test]
    fn tsui_selection_and_default_palette() {
        let d = tsui_theme(true, None, true).expect("socket without config uses defaults");
        assert_eq!(d.view_bg, Color::Rgb(0x0F, 0x11, 0x15));
        assert_eq!(d.bg, Color::Rgb(0x16, 0x19, 0x20));
        assert_eq!(d.accent, Color::Rgb(0x7A, 0xA2, 0xF7));
        assert_eq!(d.fg, Color::Rgb(0xE6, 0xE9, 0xEF));
        assert_eq!(d.muted, Color::Rgb(0x8B, 0x92, 0xA5));
        assert_eq!(d.highlight_bg, Color::Rgb(0x3A, 0x41, 0x52));
        assert!(tsui_theme(false, Some("bg=#000000"), false).is_some());
        assert!(tsui_theme(false, Some("bg=#000000"), true).is_none(), "KDE stays untouched");
        assert!(tsui_theme(false, None, false).is_none());
    }
}
