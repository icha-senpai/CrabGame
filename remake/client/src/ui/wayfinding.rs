//! One-shot scroll and highlight for a destination in the game's scroll pane.
use super::{
    GameShell,
    theme::{GOLD, rgb},
};
use gpui::{Pixels, canvas, prelude::*, px};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum AnchorKind {
    Action,
    Encounter,
    Quest,
    Crop,
    Plots,
    Shop,
    BagItem,
    Order,
    Orders,
    Bar,
    Contract,
    Task,
}

#[derive(Clone)]
pub(super) struct Destination {
    pub route: String,
    pub anchor: Option<(AnchorKind, String)>,
    pub missing: Vec<String>,
    pub needed_level: Option<(String, u32)>,
}

impl Destination {
    pub fn page(route: impl Into<String>) -> Self {
        Self {
            route: route.into(),
            anchor: None,
            missing: Vec::new(),
            needed_level: None,
        }
    }

    pub fn at(route: impl Into<String>, kind: AnchorKind, id: impl Into<String>) -> Self {
        Self {
            anchor: Some((kind, id.into())),
            ..Self::page(route)
        }
    }
}

pub(super) struct FocusCue {
    kind: AnchorKind,
    id: String,
    until: Instant,
    // Set during layout; the next render must not pull the player back if they scroll.
    handled: Rc<Cell<bool>>,
}

impl GameShell {
    pub(super) fn go_to(&mut self, destination: &Destination, cx: &mut gpui::Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        self.modal = None;
        self.go(&destination.route, cx);
        if let Some((kind, id)) = &destination.anchor {
            match kind {
                AnchorKind::Action if destination.route == "/skill/fishing" => {
                    self.fishing_water = Some(id.clone())
                }
                AnchorKind::Quest => {
                    if let Some(p) = &self.player {
                        self.quest_filter = if p.quest_done(id) {
                            1
                        } else if p.quests.contains_key(id)
                            || crabgame_engine::catalog::DATA
                                .quests
                                .iter()
                                .any(|q| q.id == *id && p.quest_available(q))
                        {
                            0
                        } else {
                            2
                        };
                    }
                }
                AnchorKind::Shop => self.town.reveal_item(id),
                AnchorKind::Order | AnchorKind::Orders => self.town.open_orders(),
                AnchorKind::Bar => self.town.open_bar(),
                AnchorKind::Contract => self.guild_ui.reveal_contracts(),
                _ => {}
            }
            self.focus_cue = Some(FocusCue {
                kind: *kind,
                id: id.clone(),
                until: Instant::now() + Duration::from_millis(2600),
                handled: Rc::new(Cell::new(false)),
            });
            cx.notify();
        }
    }

    pub(super) fn cue_id(&self, kind: AnchorKind) -> Option<&str> {
        self.focus_cue
            .as_ref()
            .filter(|cue| cue.kind == kind)
            .map(|cue| cue.id.as_str())
    }

    pub(super) fn point_at<E: Styled + ParentElement>(
        &self,
        kind: AnchorKind,
        id: &str,
        card: E,
    ) -> E {
        let Some(cue) = self
            .focus_cue
            .as_ref()
            .filter(|c| c.kind == kind && c.id == id && Instant::now() < c.until)
        else {
            return card;
        };
        let handled = cue.handled.clone();
        let scroll = self.scroll.clone();
        card.relative().border_1().border_color(rgb(GOLD)).child(
            canvas(
                move |bounds, window, _| {
                    if handled.get() {
                        return;
                    }
                    let origin = bounds.center().y;
                    let handle = scroll.clone();
                    let once = handled.clone();
                    // The outer scroll element publishes its bounds after its children prepaint.
                    window.on_next_frame(move |window, _| {
                        if once.replace(true) {
                            return;
                        }
                        let viewport = handle.bounds();
                        let mut offset = handle.offset();
                        offset.y = centered_offset(
                            offset.y,
                            origin,
                            viewport.center().y,
                            handle.max_offset().y,
                        );
                        handle.set_offset(offset);
                        window.refresh();
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}

fn centered_offset(offset: Pixels, target: Pixels, viewport: Pixels, max: Pixels) -> Pixels {
    (offset - (target - viewport)).clamp(-max, px(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_centers_when_possible_and_clamps_at_content_edges() {
        assert_eq!(
            centered_offset(px(-20.), px(320.), px(200.), px(300.)),
            px(-140.)
        );
        assert_eq!(centered_offset(px(0.), px(60.), px(200.), px(300.)), px(0.));
        assert_eq!(
            centered_offset(px(-20.), px(800.), px(200.), px(300.)),
            px(-300.)
        );
    }
}
