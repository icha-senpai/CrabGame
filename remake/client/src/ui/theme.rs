pub const BACKGROUND: u32 = 0x0c0b14;
pub const INSET: u32 = 0x12111d;
pub const PANEL: u32 = 0x181726;
pub const PANEL_HOVER: u32 = 0x242136;
pub const BORDER: u32 = 0x2b2839;
pub const INK: u32 = 0xece4d3;
pub const MUTED: u32 = 0x9d98ae;
pub const GOLD: u32 = 0xe2b65a;
pub const HIGHLIGHT: u32 = 0x302719;
pub const DISPLAY_FONT: &str = "Marcellus SC";
pub const BODY_FONT: &str = "Alegreya Sans";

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
pub struct DisplayPrefs {
    pub theme: ThemeMode,
}
impl Global for DisplayPrefs {}

impl DisplayPrefs {
    fn path() -> Option<PathBuf> {
        if std::env::var_os("CRABGAME_EPHEMERAL").is_some() {
            return None;
        }
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|home| home.join("Aetheria").join("display.json"))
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

thread_local! { static LIGHT: Cell<bool> = const { Cell::new(false) }; }

/// Resolve our shared style helpers against the current renderer's palette. Like CSS
/// custom properties, the palette only affects this element construction, not state or
/// other windows. Child entities that build their own elements enter their own scope.
pub fn with_palette<T>(
    mode: ThemeMode,
    appearance: WindowAppearance,
    render: impl FnOnce() -> T,
) -> T {
    let light = match mode {
        ThemeMode::System => matches!(
            appearance,
            WindowAppearance::Light | WindowAppearance::VibrantLight
        ),
        ThemeMode::Dark => false,
        ThemeMode::Light => true,
    };
    struct Restore<'a>(&'a Cell<bool>, bool);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    LIGHT.with(|slot| {
        let _restore = Restore(slot, slot.replace(light));
        render()
    })
}

pub fn rgb(token: u32) -> Rgba {
    let resolved = LIGHT.with(|light| {
        if !light.get() {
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
