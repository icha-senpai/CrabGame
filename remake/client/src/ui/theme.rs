pub const BACKGROUND: u32 = 0x0c0b14;
pub const INSET: u32 = 0x12111d;
pub const PANEL: u32 = 0x181726;
pub const PANEL_HOVER: u32 = 0x242136;
pub const BORDER: u32 = 0x2b2839;
pub const INK: u32 = 0xece4d3;
pub const MUTED: u32 = 0x9d98ae;
pub const GOLD: u32 = 0xe2b65a;
pub const HIGHLIGHT: u32 = 0x302719;
const DISPLAY_FONT: &str = "Marcellus SC";
const BODY_FONT: &str = "Alegreya Sans";
#[cfg(target_os = "windows")]
const PLAIN_FONT: &str = "Segoe UI";
#[cfg(target_os = "macos")]
const PLAIN_FONT: &str = "Helvetica Neue";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const PLAIN_FONT: &str = "sans-serif";

use gpui::{App, Global, Rgba, WindowAppearance};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, path::PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Default, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayPrefs {
    pub theme: ThemeMode,
    pub text: TextSize,
    pub high_contrast: bool,
    pub plain_font: bool,
    pub reduce_motion: bool,
}
impl Global for DisplayPrefs {}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
    ExtraLarge,
}

impl TextSize {
    pub const ALL: [(Self, &str); 4] = [
        (Self::Small, "Small text"),
        (Self::Normal, "Normal text"),
        (Self::Large, "Large text"),
        (Self::ExtraLarge, "Extra-large text"),
    ];

    pub fn scale(self) -> f32 {
        match self {
            Self::Small => 0.9,
            Self::Normal => 1.,
            Self::Large => 1.12,
            Self::ExtraLarge => 1.25,
        }
    }
}

impl DisplayPrefs {
    fn path() -> Option<PathBuf> {
        device_preferences("display.json")
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default()
    }
    pub fn save(self) -> std::io::Result<()> {
        if let Some(path) = Self::path() {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let json = serde_json::to_vec(&self)?;
            std::fs::write(path, json)?;
        }
        Ok(())
    }
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

pub(super) fn device_preferences(file: &str) -> Option<PathBuf> {
    if std::env::var_os("CRABGAME_EPHEMERAL").is_some() {
        return None;
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|home| home.join("Aetheria").join(file))
}

#[derive(Clone, Copy, Default)]
struct Palette {
    light: bool,
    high_contrast: bool,
    plain_font: bool,
}

thread_local! {
    static PALETTE: Cell<Palette> = const { Cell::new(Palette { light: false, high_contrast: false, plain_font: false }) };
}

/// Resolve our shared style helpers against the current renderer's palette. Like CSS
/// custom properties, the palette only affects this element construction, not state or
/// other windows. Child entities that build their own elements enter their own scope.
pub fn with_palette<T>(
    prefs: DisplayPrefs,
    appearance: WindowAppearance,
    render: impl FnOnce() -> T,
) -> T {
    let light = match prefs.theme {
        ThemeMode::System => matches!(
            appearance,
            WindowAppearance::Light | WindowAppearance::VibrantLight
        ),
        ThemeMode::Dark => false,
        ThemeMode::Light => true,
    };
    struct Restore<'a>(&'a Cell<Palette>, Palette);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    PALETTE.with(|slot| {
        let _restore = Restore(
            slot,
            slot.replace(Palette {
                light,
                high_contrast: prefs.high_contrast,
                plain_font: prefs.plain_font,
            }),
        );
        render()
    })
}

pub fn display_font() -> &'static str {
    if PALETTE.with(|slot| slot.get().plain_font) {
        PLAIN_FONT
    } else {
        DISPLAY_FONT
    }
}

pub fn body_font() -> &'static str {
    if PALETTE.with(|slot| slot.get().plain_font) {
        PLAIN_FONT
    } else {
        BODY_FONT
    }
}

pub(super) fn is_light() -> bool {
    PALETTE.with(|slot| slot.get().light)
}

pub(super) fn is_high_contrast() -> bool {
    PALETTE.with(|slot| slot.get().high_contrast)
}

pub fn rgb(token: u32) -> Rgba {
    let resolved = PALETTE.with(|slot| {
        let prefs = slot.get();
        if prefs.high_contrast && prefs.light {
            match token {
                BACKGROUND | PANEL => 0xffffff,
                INSET | PANEL_HOVER => 0xf2f2f2,
                BORDER => 0x665d50,
                INK => 0x17120e,
                MUTED => 0x38332b,
                GOLD => 0x623700,
                HIGHLIGHT => 0xf5e5bb,
                0x161125 => 0xf1f1f1,
                0x512937 => 0xffe2e2,
                0xffd6db => 0x701818,
                0x1c392c => 0xdce5d6,
                0x584133 => 0xe4cb91,
                _ => token,
            }
        } else if prefs.high_contrast {
            match token {
                BACKGROUND => 0x08090d,
                INSET => 0x121419,
                PANEL => 0x16191f,
                PANEL_HOVER => 0x242936,
                BORDER => 0x9992a9,
                INK => 0xfffcf6,
                MUTED => 0xe1dbe5,
                GOLD => 0xffdc82,
                HIGHLIGHT => 0x382c0f,
                _ => token,
            }
        } else if !prefs.light {
            token
        } else {
            match token {
                BACKGROUND => 0xf3ede1,
                INSET => 0xe9e1cf,
                PANEL => 0xfffaf0,
                PANEL_HOVER => 0xffffff,
                BORDER => 0xd8ccb7,
                INK => 0x2a2418,
                MUTED => 0x5e5647,
                GOLD => 0x855a0e,
                HIGHLIGHT => 0xede0bc,
                0x161125 => 0xe9dbc2, // title and entry backdrop
                0x512937 => 0xf4d3cc, // error banner and ink
                0xffd6db => 0x842b23,
                0x1c392c => 0xdce5d6, // the green felt of the tavern
                0x584133 => 0xe4cb91, // selected text
                _ => token,
            }
        }
    });
    gpui::rgb(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_preferences_keep_their_theme_and_default_new_options() {
        let p: DisplayPrefs = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(p.theme, ThemeMode::Dark);
        assert_eq!(p.text, TextSize::Normal);
        assert!(!p.high_contrast && !p.plain_font && !p.reduce_motion);
        assert_eq!(TextSize::ExtraLarge.scale(), 1.25);
    }

    #[test]
    fn high_contrast_palette_preserves_readability_in_both_themes() {
        fn luminance(color: Rgba) -> f32 {
            let linear = |v: f32| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
        }
        for theme in [ThemeMode::Light, ThemeMode::Dark] {
            with_palette(
                DisplayPrefs {
                    theme,
                    high_contrast: true,
                    plain_font: true,
                    ..Default::default()
                },
                WindowAppearance::Dark,
                || {
                    for background in [BACKGROUND, INSET, PANEL, HIGHLIGHT] {
                        let base = luminance(rgb(background));
                        for foreground in [INK, MUTED, GOLD] {
                            let text = luminance(rgb(foreground));
                            assert!((base.max(text) + 0.05) / (base.min(text) + 0.05) >= 7.);
                        }
                    }
                    assert_eq!(display_font(), body_font());
                },
            );
        }
        assert_eq!(display_font(), DISPLAY_FONT);
    }
}
