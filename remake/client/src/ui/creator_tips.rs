use std::time::Duration;

use crabgame_engine::catalog::{ItemTip, TipTone};

use super::*;

/// GPUI owns hover timing, clipping and dismissal. The accessible description
/// puts the same information on the trigger for keyboard and screen readers.
pub(super) fn text(trigger: Stateful<Div>, text: &'static str) -> Stateful<Div> {
    attach(trigger, Content::Text(text))
}

pub(super) fn item(trigger: Stateful<Div>, item: &'static ItemTip) -> Stateful<Div> {
    attach(
        trigger.aria_description(item_text(item)),
        Content::Item(item),
    )
}

fn item_text(item: &ItemTip) -> String {
    std::iter::once(item.sub.text.as_str())
        .chain((!item.body.is_empty()).then_some(item.body.as_str()))
        .chain(item.lines.iter().map(|line| line.text.as_str()))
        .collect::<Vec<_>>()
        .join(". ")
}

fn attach(trigger: Stateful<Div>, content: Content) -> Stateful<Div> {
    trigger
        .tooltip_show_delay(Duration::from_millis(180))
        .tooltip(move |_, cx| cx.new(|_| Tip(content)).into())
}

#[derive(Clone, Copy)]
enum Content {
    Text(&'static str),
    Item(&'static ItemTip),
}

struct Tip(Content);

impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        with_palette(DisplayPrefs::get(cx), window.appearance(), || {
            let card = column()
                .id("creator-tooltip")
                .role(Role::Tooltip)
                .p_3()
                .gap_1()
                .rounded_lg()
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(PANEL))
                .text_color(rgb(INK))
                .font_family(body_font())
                .shadow_md();
            match self.0 {
                Content::Text(text) => card
                    .aria_label(format!("Tooltip: {text}"))
                    .child(div().text_sm().child(text)),
                Content::Item(item) => {
                    let subtitle = item.sub.color.as_deref().map_or(MUTED, |value| {
                        if value == "var(--gold)" {
                            GOLD
                        } else {
                            color(value)
                        }
                    });
                    card.w(px(332.))
                        .aria_label(format!("Tooltip: {}. {}", item.title, item_text(item)))
                        .child(
                            div()
                                .font_family(display_font())
                                .text_color(rgb(GOLD))
                                .child(item.title.clone()),
                        )
                        .child(label(item.sub.text.clone()).text_color(rgb(subtitle)))
                        .children(
                            (!item.body.is_empty())
                                .then(|| label(item.body.clone()).text_color(rgb(INK))),
                        )
                        .children(item.lines.iter().map(|line| {
                            let tint = match line.kind {
                                TipTone::Ok => 0x62c17e,
                                TipTone::Bad => 0xe0554b,
                                TipTone::Gold => GOLD,
                                TipTone::Muted => MUTED,
                            };
                            label(format!("• {}", line.text))
                                .w_full()
                                .text_color(rgb(tint))
                        }))
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crabgame_engine::catalog::DATA;

    #[test]
    fn every_preview_tile_and_exclusive_talent_has_tooltip_content() {
        let ids = DATA
            .roles
            .iter()
            .chain(&DATA.origins)
            .flat_map(|choice| choice.equip.iter().chain(choice.items.keys()))
            .map(String::as_str)
            .chain(Player::STARTER_TOOLS);
        for id in ids {
            let tip = &DATA.creator.item_tips[id];
            assert_eq!(tip.title, DATA.label(id));
            assert!(!tip.sub.text.is_empty());
            assert!(item_text(tip).contains("Sells for"));
        }
        for talent in DATA
            .talents
            .iter()
            .filter(|t| t.role.is_some() || t.race.is_some())
        {
            assert!(DATA.creator.talent_tips[&talent.id].ends_with(" per rank"));
        }
        let sword = item_text(&DATA.creator.item_tips["bronze_sword"]);
        for line in [
            "+7 Melee accuracy",
            "6% crit chance",
            "12% chance to cause bleeding",
            "Requires Attack 1",
            "If worn: power +8%",
        ] {
            assert!(sword.contains(line), "missing tooltip line: {line}");
        }
    }
}
