use std::{fmt::Write as _, io::Write as _, sync::Arc};

use crabgame_engine::{appearance::Kind, catalog::DATA};
use gpui::{ClipboardItem, Image, ImageFormat, RenderImage, img};
use resvg::{tiny_skia, usvg};

use super::{recap_view::duration, *};
use crate::assets::{GameAssets, UI_FONTS};

#[derive(Clone)]
pub(super) struct HeroCard {
    image: Result<(Arc<Image>, Arc<RenderImage>), String>,
    filename: String,
    status: Option<String>,
}

pub(super) fn open_button(cx: &Context<GameShell>) -> Stateful<Div> {
    button(cx, "hero-card", "Hero card", true, false, |ui, _, cx| {
        if let Some(p) = &ui.player {
            ui.modal = Some(Modal::HeroCard(HeroCard {
                image: render(p).and_then(|png| {
                    let image = Arc::new(Image::from_bytes(ImageFormat::Png, png));
                    let preview = image
                        .to_image_data(cx.svg_renderer())
                        .map_err(|e| e.to_string())?;
                    Ok((image, preview))
                }),
                filename: filename(&p.profile.name),
                status: None,
            }));
            cx.notify();
        }
    })
}

impl GameShell {
    pub(super) fn hero_card_modal(&self, card: HeroCard, cx: &Context<Self>) -> Div {
        let body = match card.image {
            Ok((image, preview)) => {
                let copy = image.clone();
                column()
                    .child(
                        div()
                            .id("hero-card-preview")
                            .role(Role::Image)
                            .aria_label("Hero card preview")
                            .w_full()
                            .child(
                                img(preview)
                                    .w_full()
                                    .h(px(if self.narrow { 220. } else { 310. }))
                                    .rounded_md(),
                            ),
                    )
                    .child(label("Made on this device. Nothing is uploaded."))
                    .child(
                        row()
                            .justify_end()
                            .child(button(
                                cx,
                                "hero-card-save",
                                "Save PNG",
                                true,
                                false,
                                move |_, _, cx| {
                                    let image = image.clone();
                                    let directory = std::env::current_dir().unwrap_or_default();
                                    let choice =
                                        cx.prompt_for_new_path(&directory, Some(&card.filename));
                                    cx.spawn(async move |weak, cx| {
                                        let status = match choice.await {
                                            Ok(Ok(Some(path))) => match std::fs::OpenOptions::new()
                                                .write(true)
                                                .create_new(true)
                                                .open(path)
                                                .and_then(|mut file| file.write_all(&image.bytes))
                                            {
                                                Ok(()) => "Hero card saved.".into(),
                                                Err(e) => format!("Could not save hero card: {e}"),
                                            },
                                            Ok(Ok(None)) => return,
                                            _ => "Could not open the save dialog.".into(),
                                        };
                                        let _ = weak
                                            .update(cx, |ui, cx| ui.hero_card_status(status, cx));
                                    })
                                    .detach();
                                },
                            ))
                            .child(button(
                                cx,
                                "hero-card-copy",
                                "Copy image",
                                true,
                                false,
                                move |ui, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_image(&copy));
                                    ui.hero_card_status("Hero card copied.".into(), cx);
                                },
                            )),
                    )
            }
            Err(error) => column().child(label(format!("Could not draw the hero card: {error}"))),
        };
        panel()
            .w(px(680.))
            .max_w_full()
            .child(
                row()
                    .justify_between()
                    .child(heading("Hero card"))
                    .child(button(
                        cx,
                        "close-hero-card",
                        "Close",
                        true,
                        false,
                        |ui, _, cx| ui.cancel(cx),
                    )),
            )
            .child(body)
            .children(card.status.map(|text| {
                label(text.clone())
                    .id("hero-card-status")
                    .role(Role::Status)
                    .aria_label(text)
            }))
    }

    fn hero_card_status(&mut self, status: String, cx: &mut Context<Self>) {
        if let Some(Modal::HeroCard(card)) = &mut self.modal {
            card.status = Some(status);
            cx.notify();
        }
    }
}

fn filename(name: &str) -> String {
    let slug = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase();
    format!(
        "aetheria-{}.png",
        if slug.is_empty() { "hero" } else { &slug }
    )
}

fn text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn render(p: &Player) -> Result<Vec<u8>, String> {
    let assets = GameAssets::new().map_err(|e| e.to_string())?;
    let (avatar, tint) = p.portrait();
    let tint = format!("#{:06x}", color(tint));
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="675">
<defs><radialGradient id="bg" cx=".3" cy=".35" r=".82"><stop stop-color="#221d3a"/><stop offset="1" stop-color="#0c0b14"/></radialGradient>
<radialGradient id="glow"><stop stop-color="{tint}" stop-opacity=".42"/><stop offset="1" stop-color="{tint}" stop-opacity="0"/></radialGradient></defs>
<rect width="1200" height="675" fill="url(#bg)"/>
<rect x="18" y="18" width="1164" height="639" rx="26" fill="none" stroke="#e2b65a" stroke-opacity=".6" stroke-width="2"/>
<circle cx="250" cy="250" r="170" fill="url(#glow)"/>
<circle cx="250" cy="250" r="104" fill="#15121f" stroke="{tint}" stroke-width="3"/>
<text x="92" y="70" font-family="Marcellus SC" font-size="26" letter-spacing="6" fill="#e2b65a">AETHERIA</text>
<text x="1148" y="629" text-anchor="end" font-family="Alegreya Sans" font-size="20" fill="#a9a3b8">3vynia.itch.io/aetheria</text>"##
    );
    glyph(&mut svg, &assets, "crown", 52, 44, 30, GOLD);
    glyph(&mut svg, &assets, avatar, 184, 184, 132, color(&tint));
    let title = p
        .equipped_cosmetic(Kind::Title)
        .and_then(|id| Kind::Title.find(id));
    let name_size = (660 / p.profile.name.chars().count().max(1)).clamp(16, 46);
    let _ = write!(
        svg,
        r##"<g text-anchor="middle"><text x="250" y="420" font-family="Marcellus SC" font-size="{name_size}" fill="#ece4d3">{}</text>
<text x="250" y="456" font-size="24" fill="#e2b65a">{}</text>
<text x="250" y="502" font-size="22" fill="#ece4d3">{}</text></g>"##,
        text(&p.profile.name),
        title.map_or_else(String::new, |v| text(&v.label())),
        text(&format!("{} · {}", p.role().name, p.difficulty().name))
    );
    let _ = write!(svg, r##"<g font-family="Alegreya Sans">"##);
    for (i, (label, value)) in [
        ("Hero level", p.hero_level().to_string()),
        ("Total level", p.total_level().to_string()),
        ("Combat level", p.combat_level().to_string()),
        ("Time played", duration(p.stats.seconds)),
        ("Rebirths", p.aether.count.to_string()),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 470 + i % 3 * 230;
        let y = 150 + i / 3 * 104;
        let _ = write!(
            svg,
            r##"<text x="{x}" y="{y}" font-size="44" fill="#e2b65a">{value}</text><text x="{x}" y="{}" font-size="20" fill="#a9a3b8">{label}</text>"##,
            y + 30
        );
    }
    let mut skills: Vec<_> = DATA.skills.iter().collect();
    skills.sort_by(|a, b| p.skill_xp[&b.id].total_cmp(&p.skill_xp[&a.id]));
    let _ = write!(
        svg,
        r##"<text x="470" y="370" letter-spacing="3" fill="#a9a3b8">BEST SKILLS</text>"##
    );
    for (i, skill) in skills.into_iter().take(4).enumerate() {
        let x = 470 + i as u32 % 2 * 340;
        let y = 392 + i as u32 / 2 * 50;
        glyph(
            &mut svg,
            &assets,
            &skill.icon,
            x,
            y,
            34,
            color(&skill.color),
        );
        let _ = write!(
            svg,
            r##"<text x="{}" y="{}" font-size="24" fill="#ece4d3">{}</text><text x="{}" y="{}" text-anchor="end" font-size="24" fill="#e2b65a">{}</text>"##,
            x + 46,
            y + 26,
            text(&skill.name),
            x + 310,
            y + 26,
            p.level(&skill.id)
        );
    }
    let rare: Vec<_> = DATA
        .items
        .iter()
        .filter(|(_, it)| it.myth.is_some())
        .collect();
    let mut finds: Vec<_> = rare
        .iter()
        .filter(|(id, _)| p.mythics.get(*id).is_some_and(|n| *n > 0) || p.discoveries.contains(*id))
        .collect();
    finds.sort_by_key(|(_, it)| match it.myth.as_deref() {
        Some("mythic") => 0,
        Some("legendary") => 1,
        _ => 2,
    });
    let _ = write!(
        svg,
        r##"<text x="470" y="520" letter-spacing="3" fill="#a9a3b8">MYTHIC FINDS  {}/{}</text>"##,
        finds.len(),
        rare.len()
    );
    if finds.is_empty() {
        svg.push_str(
            r##"<text x="470" y="556" font-size="20" fill="#a9a3b8">No rare finds yet.</text>"##,
        );
    }
    for (i, (_, item)) in finds.into_iter().take(10).enumerate() {
        glyph(
            &mut svg,
            &assets,
            &item.icon,
            474 + i as u32 * 58,
            540,
            36,
            item.tint.as_deref().map_or(GOLD, color),
        );
    }
    svg.push_str("</g></svg>");

    let mut options = usvg::Options {
        font_family: "Alegreya Sans".into(),
        ..Default::default()
    };
    for font in UI_FONTS {
        options.fontdb_mut().load_font_data(font.to_vec());
    }
    let tree = usvg::Tree::from_str(&svg, &options).map_err(|e| e.to_string())?;
    let mut pixmap = tiny_skia::Pixmap::new(1200, 675).ok_or("Image allocation failed.")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| e.to_string())
}

fn glyph(out: &mut String, assets: &GameAssets, icon: &str, x: u32, y: u32, size: u32, color: u32) {
    if let Some((path, width, height)) = assets.icon_path(icon) {
        let path = text(path).replace('"', "&quot;");
        let _ = write!(
            out,
            r##"<g transform="translate({x} {y}) scale({} {})"><path fill="#{color:06x}" d="{path}"/></g>"##,
            f64::from(size) / f64::from(*width),
            f64::from(size) / f64::from(*height)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_renders_png_and_escapes_hero_names() {
        assert_eq!(text("G & <G>"), "G &amp; &lt;G&gt;");
        assert_eq!(filename("../G & Go"), "aetheria-g-go.png");
        let mut player = Player::new(Profile {
            name: "Card Fixture".into(),
            ..Profile::default()
        })
        .unwrap();
        player.profile.name = "A & <B>".into();
        let png = render(&player).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..24], &[0, 0, 4, 176, 0, 0, 2, 163]);
    }
}
