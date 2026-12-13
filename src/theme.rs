use std::fs;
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
}

impl ThemeWatcher {
    pub fn new(path: PathBuf) -> Self {
        let stamp = file_stamp(&path);
        let mode = detect_mode_from_path(&path);
        Self { path, stamp, mode }
    }

    pub fn mode(&self) -> ThemeMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
    }

    pub fn refresh(&mut self) -> bool {
        let next_stamp = file_stamp(&self.path);
        if next_stamp == self.stamp {
            return false;
        }
        self.stamp = next_stamp;
        let next_mode = detect_mode_from_path(&self.path);
        if next_mode != self.mode {
            self.mode = next_mode;
            true
        } else {
            false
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
}
