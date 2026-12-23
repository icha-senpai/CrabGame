use std::{borrow::Cow, collections::BTreeMap};

use crabgame_engine::catalog::DATA;
use gpui::{AssetSource, Result, SharedString};

const ICON_CATALOG: &str = include_str!("../../../src/game/icons.json");
pub const CROWN_IMAGE: &str = "images/crown.png";
pub const MAP_LAND: &str = "images/map-land.svg";
pub const MAP_ROADS: &str = "images/map-roads.svg";
pub const CREATOR_AURA_DARK: &str = "images/creator-aura-dark.svg";
pub const CREATOR_AURA_LIGHT: &str = "images/creator-aura-light.svg";
const CREATOR_AURA_SVG: &str = include_str!("../assets/creator-aura.svg");
const CREATOR_TILE: &str = "images/creator-tiles/";
const WALKED_ROADS: &str = "images/map-walked/";
const CROWN_PNG: &[u8] = include_bytes!("../../../public/icons/icon-192.png");
pub const UI_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/MarcellusSC-Regular.ttf"),
    include_bytes!("../assets/fonts/AlegreyaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/AlegreyaSans-Bold.ttf"),
];

pub(crate) type Icon = (String, u32, u32);

pub struct GameAssets {
    icons: BTreeMap<String, Icon>,
}

impl GameAssets {
    pub fn new() -> Result<Self> {
        Ok(Self {
            icons: serde_json::from_str(ICON_CATALOG)?,
        })
    }

    pub(crate) fn icon_path(&self, id: &str) -> Option<&Icon> {
        self.icons.get(id)
    }
}

impl AssetSource for GameAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == CROWN_IMAGE {
            return Ok(Some(Cow::Borrowed(CROWN_PNG)));
        }
        if matches!(path, CREATOR_AURA_DARK | CREATOR_AURA_LIGHT) {
            return Ok(Some(Cow::Owned(creator_aura(path == CREATOR_AURA_LIGHT))));
        }
        if let Some(tile) = path
            .strip_prefix(CREATOR_TILE)
            .and_then(|id| id.strip_suffix(".svg"))
        {
            return Ok(creator_tile_svg(tile));
        }
        if matches!(path, MAP_LAND | MAP_ROADS) {
            let m = &DATA.world;
            let (paths, paint) = if path == MAP_LAND {
                (&m.land, r#"fill="white""#)
            } else {
                (
                    &m.roads,
                    r#"fill="none" stroke="white" stroke-width="4" stroke-dasharray="10 11""#,
                )
            };
            return Ok(Some(map_svg(&paths.join(" "), paint)));
        }
        if let Some(index) = path
            .strip_prefix(WALKED_ROADS)
            .and_then(|rest| rest.strip_suffix(".svg"))
            .and_then(|index| index.parse::<usize>().ok())
        {
            return Ok(DATA.world.roads.get(index).map(|road| {
                map_svg(
                    road,
                    r#"fill="none" stroke="white" stroke-width="5" stroke-linecap="round""#,
                )
            }));
        }

        let Some(id) = path
            .strip_prefix("icons/")
            .and_then(|rest| rest.strip_suffix(".svg"))
        else {
            return Ok(None);
        };
        let Some((data, width, height)) = self.icons.get(id) else {
            return Ok(None);
        };

        // The checked-in catalog supplies path data and dimensions, not markup.
        let data = data
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('"', "&quot;");
        Ok(Some(Cow::Owned(
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"><path d="{data}"/></svg>"#
            )
            .into_bytes(),
        )))
    }

    fn list(&self, prefix: &str) -> Result<Vec<SharedString>> {
        Ok([
            CROWN_IMAGE,
            MAP_LAND,
            MAP_ROADS,
            CREATOR_AURA_DARK,
            CREATOR_AURA_LIGHT,
        ]
        .into_iter()
        .map(str::to_owned)
        .chain((0..DATA.world.roads.len()).map(walked_road))
        .chain(self.icons.keys().map(|id| format!("icons/{id}.svg")))
        .filter(|path| path.starts_with(prefix))
        .map(SharedString::from)
        .collect())
    }
}

fn creator_aura(light: bool) -> Vec<u8> {
    let (corner, indigo, lower) = if light {
        (".20", ".08", ".10")
    } else {
        (".11", ".13", ".08")
    };
    CREATOR_AURA_SVG
        .replace("@corner@", corner)
        .replace("@indigo@", indigo)
        .replace("@lower@", lower)
        .into_bytes()
}

pub fn creator_tile(tint: u32, light: bool) -> String {
    format!(
        "{CREATOR_TILE}{tint:06x}-{}.svg",
        if light { "light" } else { "dark" }
    )
}

fn creator_tile_svg(id: &str) -> Option<Cow<'static, [u8]>> {
    let (tint, palette) = id.split_once('-')?;
    let tint = u32::from_str_radix(tint, 16).ok()?;
    if tint > 0xffffff {
        return None;
    }
    let (hi, lo) = match palette {
        "light" => (0xfffaf0, 0xddd3bf),
        "dark" => (0x1b1a28, 0x07060c),
        _ => return None,
    };
    let blend = |base, alpha| {
        let rgb = gpui::rgb(base).blend(gpui::rgba(tint << 8 | alpha));
        let channel = |f: f32| (f * 255.).round() as u32;
        channel(rgb.r) << 16 | channel(rgb.g) << 8 | channel(rgb.b)
    };
    // Match .tile's CSS farthest-corner circle and 75% colour stop.
    Some(Cow::Owned(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 100 100"><defs><radialGradient id="tile" cx="30" cy="22" r="104.8" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#{:06x}"/><stop offset=".75" stop-color="#{:06x}"/></radialGradient></defs><path d="M0 0h100v100H0z" fill="url(#tile)"/></svg>"##,
        blend(hi, 140), blend(lo, 56),
    ).into_bytes()))
}

pub fn walked_road(index: usize) -> String {
    format!("{WALKED_ROADS}{index}.svg")
}

fn map_svg(path: &str, paint: &str) -> Cow<'static, [u8]> {
    let map = &DATA.world;
    Cow::Owned(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}"><path d="{path}" {paint}/></svg>"#,
        map.width, map.height,
    ).into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_icon_is_available_as_a_scalable_asset() -> Result<()> {
        let assets = GameAssets::new()?;
        let paths = assets.list("icons/")?;
        assert!(!paths.is_empty());
        for path in paths {
            let svg = assets.load(path.as_ref())?.expect("listed SVG");
            let svg = std::str::from_utf8(&svg)?;
            assert!(svg.starts_with("<svg "));
            assert!(svg.contains("<path d=\""));
        }
        assert!(assets.load("icons/not-in-catalog.svg")?.is_none());
        Ok(())
    }

    #[test]
    fn creator_aura_has_distinct_gold_and_hearth_regions() {
        use resvg::{tiny_skia, usvg};
        let tree = usvg::Tree::from_data(&creator_aura(false), &usvg::Options::default()).unwrap();
        let mut pixels = tiny_skia::Pixmap::new(480, 270).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut pixels.as_mut(),
        );
        let gold = pixels.pixel(240, 102).unwrap();
        let hearth = pixels.pixel(240, 269).unwrap();
        assert!(gold.alpha() > 30);
        assert!(gold.green() > hearth.green());
        assert!(hearth.red() > 20);
    }

    #[test]
    fn original_crown_image_is_embedded() -> Result<()> {
        let assets = GameAssets::new()?;
        let image = assets.load(CROWN_IMAGE)?.expect("crown image");
        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
        Ok(())
    }
}
