use std::{borrow::Cow, collections::BTreeMap};

use crabgame_engine::catalog::DATA;
use gpui::{AssetSource, Result, SharedString};

const ICON_CATALOG: &str = include_str!("../../../src/game/icons.json");
pub const CROWN_IMAGE: &str = "images/crown.png";
pub const MAP_LAND: &str = "images/map-land.svg";
pub const MAP_ROADS: &str = "images/map-roads.svg";
const WALKED_ROADS: &str = "images/map-walked/";
const CROWN_PNG: &[u8] = include_bytes!("../../../public/icons/icon-192.png");
pub const UI_FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/MarcellusSC-Regular.ttf"),
    include_bytes!("../assets/fonts/AlegreyaSans-Regular.ttf"),
    include_bytes!("../assets/fonts/AlegreyaSans-Bold.ttf"),
];

type Icon = (String, u32, u32);

pub struct GameAssets {
    icons: BTreeMap<String, Icon>,
}

impl GameAssets {
    pub fn new() -> Result<Self> {
        Ok(Self {
            icons: serde_json::from_str(ICON_CATALOG)?,
        })
    }
}

impl AssetSource for GameAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == CROWN_IMAGE {
            return Ok(Some(Cow::Borrowed(CROWN_PNG)));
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
        Ok([CROWN_IMAGE, MAP_LAND, MAP_ROADS]
            .into_iter()
            .map(str::to_owned)
            .chain((0..DATA.world.roads.len()).map(walked_road))
            .chain(self.icons.keys().map(|id| format!("icons/{id}.svg")))
            .filter(|path| path.starts_with(prefix))
            .map(SharedString::from)
            .collect())
    }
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
    fn original_crown_image_is_embedded() -> Result<()> {
        let assets = GameAssets::new()?;
        let image = assets.load(CROWN_IMAGE)?.expect("crown image");
        assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
        Ok(())
    }
}
