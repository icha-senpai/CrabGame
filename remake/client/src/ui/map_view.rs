use super::{
    game::nav,
    tracker_view::region_marks,
    wayfinding::{AnchorKind, Destination},
    *,
};
use crate::assets::{MAP_LAND, MAP_ROADS, walked_road};
use crabgame_engine::{
    Activity, FightKind,
    catalog::{Area, DATA},
};
use gpui::{
    Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, PinchEvent, Pixels, Point, ScrollEvent,
    Size, canvas, relative,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
struct Camera {
    zoom: f32,
    center: [f32; 2],
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            zoom: 1.,
            center: [0.5; 2],
        }
    }
}
impl Camera {
    fn project(self, p: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| 0.5 + self.zoom * (p[i] - self.center[i]))
    }
    fn clamp(&mut self) {
        let edge = 0.5 / self.zoom;
        self.center = self.center.map(|v| v.clamp(edge, 1. - edge));
    }
    fn zoom_at(&mut self, by: f32, anchor: [f32; 2]) {
        let old = self.zoom;
        self.zoom = (old * by).clamp(1., 3.6);
        for (coord, anchor) in self.center.iter_mut().zip(anchor) {
            *coord += (anchor - 0.5) * (old.recip() - self.zoom.recip());
        }
        self.clamp();
    }
    fn pan(&mut self, delta: [f32; 2]) {
        for (coord, delta) in self.center.iter_mut().zip(delta) {
            *coord += delta / self.zoom;
        }
        self.clamp();
    }
}

#[derive(Default)]
pub(super) struct MapView {
    camera: Camera,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    drag: Option<Drag>,
    suppress_click: Option<Instant>,
    initialized: bool,
}

struct Drag {
    button: MouseButton,
    start: Point<Pixels>,
    last: Point<Pixels>,
    moved: bool,
}

impl MapView {
    pub(super) fn enter(&mut self, p: &Player) {
        if !self.initialized {
            self.initialized = true;
            self.camera.center_on(focus_area(p));
        }
    }

    fn finish_drag(&mut self) {
        if self.drag.take().is_some_and(|drag| drag.moved) {
            self.suppress_click = Some(Instant::now());
        }
    }

    fn permits_pin_click(&mut self) -> bool {
        !self.drag.as_ref().is_some_and(|drag| drag.moved)
            && !self
                .suppress_click
                .take()
                .is_some_and(|at| at.elapsed() < Duration::from_millis(300))
    }

    fn zoom_pointer(&mut self, at: Point<Pixels>, factor: f32) {
        if let Some(bounds) = self
            .bounds
            .get()
            .filter(|bounds| bounds.size.width > px(0.) && bounds.size.height > px(0.))
        {
            let at = at - bounds.origin;
            self.camera.zoom_at(
                factor,
                [at.x / bounds.size.width, at.y / bounds.size.height],
            );
        }
    }
}

impl Camera {
    fn center_on(&mut self, area: &Area) {
        self.zoom = self.zoom.max(1.8);
        self.center = [area.x / DATA.world.width, area.y / DATA.world.height];
        self.clamp();
    }
}

impl GameShell {
    pub(super) fn world(&self, p: &Player, cx: &Context<Self>) -> Div {
        self.world_layout(p, None, cx)
    }

    pub(super) fn world_layout(
        &self,
        p: &Player,
        full: Option<Size<Pixels>>,
        cx: &Context<Self>,
    ) -> Div {
        let view = &self.world_map;
        let m = &DATA.world;
        let camera = view.camera;
        let left = camera.project([0., 0.]);
        let normalize = |x, y| [x / m.width, y / m.height];
        let here = current_area(p).map(|a| a.id.as_str());
        let tracked = region_marks(p);
        let bounds = view.bounds.clone();
        let aspect = m.width / m.height;
        let controls_height =
            px(if self.narrow { 215. } else { 170. } * DisplayPrefs::get(cx).text.scale());
        let art = |path: String, tint| {
            svg()
                .path(path)
                .absolute()
                .left(relative(left[0]))
                .top(relative(left[1]))
                .w(relative(camera.zoom))
                .h(relative(camera.zoom))
                .text_color(rgb(tint))
        };
        let board = div()
            .id("world-map-board")
            .relative()
            .w_full()
            .aspect_ratio(aspect)
            .when_some(full, |board, window_size| {
                board
                    .w((window_size.width - px(32.))
                        .min((window_size.height - controls_height) * aspect)
                        .max(px(1.)))
                    .mx_auto()
            })
            .flex_shrink_0()
            .overflow_hidden()
            .rounded_lg()
            .bg(rgb(INSET))
            .border_1()
            .border_color(rgb(BORDER))
            .track_focus(&self.map_focus)
            .capture_any_mouse_down(cx.listener(|ui, e: &MouseDownEvent, window, cx| {
                if matches!(e.button, MouseButton::Left | MouseButton::Middle) {
                    window.focus(&ui.map_focus, cx);
                    ui.world_map.suppress_click = None;
                    ui.world_map.drag = Some(Drag {
                        button: e.button,
                        start: e.position,
                        last: e.position,
                        moved: false,
                    });
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|ui, _, _, _| ui.world_map.finish_drag()),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|ui, _, _, _| ui.world_map.finish_drag()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|ui, _, _, _| ui.world_map.finish_drag()),
            )
            .on_mouse_up_out(
                MouseButton::Middle,
                cx.listener(|ui, _, _, _| ui.world_map.finish_drag()),
            )
            .on_mouse_move(cx.listener(|ui, e: &MouseMoveEvent, _, cx| {
                let view = &mut ui.world_map;
                let Some(drag) = view.drag.as_mut() else {
                    return;
                };
                if e.pressed_button != Some(drag.button) {
                    view.finish_drag();
                    return;
                }
                let moved = e.position - drag.start;
                if !drag.moved && (moved.x / px(1.)).hypot(moved.y / px(1.)) < 6. {
                    return;
                }
                if let Some(b) = view.bounds.get()
                    && b.size.width > px(0.)
                    && b.size.height > px(0.)
                {
                    drag.moved = true;
                    let delta = drag.last - e.position;
                    drag.last = e.position;
                    view.camera
                        .pan([delta.x / b.size.width, delta.y / b.size.height]);
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(move |ui, e: &ScrollEvent, _, cx| {
                if full.is_none() && !e.modifiers.control {
                    return;
                }
                let units = (e.delta.pixel_delta(px(24.)).y / px(110.)).clamp(-1.5, 1.5);
                ui.world_map.zoom_pointer(e.position, 1.3_f32.powf(units));
                cx.stop_propagation();
                cx.notify();
            }))
            .on_pinch(cx.listener(|ui, event: &PinchEvent, _, cx| {
                ui.world_map
                    .zoom_pointer(event.position, (1. + event.delta).max(0.1));
                cx.stop_propagation();
                cx.notify();
            }))
            .on_key_down(cx.listener(|ui, event: &gpui::KeyDownEvent, _, cx| {
                let camera = &mut ui.world_map.camera;
                match event.keystroke.key.as_str() {
                    "+" | "=" => camera.zoom_at(1.25, [0.5; 2]),
                    "-" => camera.zoom_at(0.8, [0.5; 2]),
                    "0" => *camera = Camera::default(),
                    "left" => camera.pan([-0.10, 0.]),
                    "right" => camera.pan([0.10, 0.]),
                    "up" => camera.pan([0., -0.10]),
                    "down" => camera.pan([0., 0.10]),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(art(MAP_LAND.into(), HIGHLIGHT))
            .child(art(MAP_ROADS.into(), BORDER))
            .children(
                DATA.areas
                    .windows(2)
                    .enumerate()
                    .filter(|(_, ends)| ends.iter().all(|area| progress(p, area).0 > 0))
                    .map(|(index, _)| art(walked_road(index), GOLD)),
            )
            .children(DATA.areas.iter().filter_map(|a| {
                let at = camera.project(normalize(a.x, a.y));
                if !visible(at) {
                    return None;
                }
                let path = format!("/combat/{}", a.id);
                let open = p.area_open(a);
                let active = here == Some(a.id.as_str());
                let (seen, total) = progress(p, a);
                let marks = tracked.get(&a.id);
                let mark_label = marks
                    .into_iter()
                    .flatten()
                    .map(|(m, n)| m.label(*n))
                    .collect::<Vec<_>>()
                    .join(" · ");
                let glyph = if open { a.icon.as_str() } else { "padlock" };
                let label_text = if open {
                    format!(
                        "{} · Level {} · {seen}/{total} creatures",
                        a.name, a.rec_lvl
                    )
                } else {
                    format!("{} · Locked by quest", a.name)
                };
                let region = Destination::page(path);
                let mut pin = pin(at, 112.).child(
                    button(
                        cx,
                        format!("map-{}", a.id),
                        a.name.clone(),
                        true,
                        active,
                        move |ui, _, cx| {
                            if ui.world_map.permits_pin_click() {
                                ui.go_to(&region, cx);
                            }
                        },
                    )
                    .role(Role::Link)
                    .aria_label(label_text)
                    .aria_description(mark_label)
                    .w_full()
                    .flex_col()
                    .gap_0()
                    .text_xs()
                    .px_1()
                    .py_1()
                    .child(icon(glyph, if active { GOLD } else { MUTED }, 19.))
                    .child(label(if open {
                        format!("Level {}", a.rec_lvl)
                    } else {
                        "Quest locked".into()
                    }))
                    .children(marks.map(|marks| {
                        row().gap_1().children(marks.iter().map(|(mark, count)| {
                            row()
                                .gap_0()
                                .child(icon(mark.icon(), GOLD, 12.))
                                .child(label(count.to_string()))
                        }))
                    })),
                );
                if open && camera.zoom >= 1.45 {
                    let dungeon = a
                        .dungeon
                        .as_ref()
                        .and_then(|id| DATA.dungeons.iter().find(|d| d.id == *id))
                        .map(|d| (&d.id, &d.name, &d.icon));
                    let bosses = a
                        .bosses
                        .iter()
                        .filter_map(|id| DATA.monster(id).map(|m| (&m.id, &m.name, &m.icon)));
                    pin =
                        pin.children(dungeon.into_iter().chain(bosses).map(|(id, name, glyph)| {
                            let to = Destination::at(
                                format!("/combat/{}", a.id),
                                AnchorKind::Encounter,
                                id,
                            );
                            button(
                                cx,
                                format!("map-extra:{id}"),
                                name.clone(),
                                true,
                                false,
                                move |ui, _, cx| {
                                    if ui.world_map.permits_pin_click() {
                                        ui.go_to(&to, cx);
                                    }
                                },
                            )
                            .w_full()
                            .mt(px(2.))
                            .px_1()
                            .py_1()
                            .text_xs()
                            .child(icon(glyph, GOLD, 12.))
                        }));
                }
                Some(pin)
            }))
            .children(m.landmarks.iter().filter_map(|l| {
                let at = camera.project(normalize(l.x, l.y));
                (visible(at) && p.screen_open(&l.to)).then(|| {
                    let short = match l.id.as_str() {
                        "tower" => "Tower",
                        "weekly" => "Weekly",
                        _ => &l.name,
                    };
                    pin(at, 68.).mt(px(1.)).child(
                        button(
                            cx,
                            format!("landmark-{}", l.id),
                            short.to_owned(),
                            true,
                            false,
                            move |ui, _, cx| {
                                if ui.world_map.permits_pin_click() {
                                    ui.go_to(&Destination::page(&l.to), cx);
                                }
                            },
                        )
                        .role(Role::Link)
                        .aria_label(l.name.clone())
                        .w_full()
                        .px_1()
                        .py_1()
                        .gap_1()
                        .text_xs()
                        .child(icon(&l.icon, GOLD, 14.)),
                    )
                })
            }));
        let focal = focus_area(p);
        let toolbar = column()
            .child(heading("World map"))
            .child(
                row()
                    .child(button(
                        cx,
                        "map-full",
                        if full.is_some() {
                            "Exit full map"
                        } else {
                            "Enter full map"
                        },
                        true,
                        full.is_some(),
                        move |ui, window, cx| {
                            ui.modal = if full.is_some() {
                                None
                            } else {
                                Some(Modal::WorldMap)
                            };
                            window.focus(&ui.map_focus, cx);
                            cx.notify();
                        },
                    ))
                    .child(map_button(
                        cx,
                        "zoom-in",
                        "Zoom in",
                        camera.zoom < 3.6,
                        |c| c.zoom_at(1.3, [0.5; 2]),
                    ))
                    .child(map_button(
                        cx,
                        "zoom-out",
                        "Zoom out",
                        camera.zoom > 1.,
                        |c| c.zoom_at(1. / 1.3, [0.5; 2]),
                    ))
                    .child(map_button(cx, "show-all", "Show all", true, |c| {
                        *c = Camera::default()
                    }))
                    .child(map_button(
                        cx,
                        "map-to-hero",
                        if here.is_some() {
                            "Focus current encounter"
                        } else {
                            "Focus next region"
                        },
                        true,
                        move |c| c.center_on(focal),
                    ))
                    .children(
                        [
                            ("Pan left", [-0.30, 0.]),
                            ("Pan right", [0.30, 0.]),
                            ("Pan up", [0., -0.30]),
                            ("Pan down", [0., 0.30]),
                        ]
                        .into_iter()
                        .map(|(name, delta)| {
                            map_button(cx, name, name, camera.zoom > 1., move |c| c.pan(delta))
                        }),
                    ),
            )
            .child(label(if full.is_some() {
                "Scroll or pinch to zoom · Drag to pan · Arrow keys, +, − and 0 · Esc to exit"
            } else {
                "Ctrl + scroll or pinch to zoom · Drag to pan · Arrow keys, +, − and 0"
            }));
        let top = toolbar.child(board);
        if full.is_some() {
            return top.flex_1().p_4();
        }
        top.child(heading("Regions"))
            .child(row().items_start().children(DATA.areas.iter().map(|a| {
                let path = format!("/combat/{}", a.id);
                let (seen, total) = progress(p, a);
                let marks = tracked.get(&a.id);
                let description = if p.area_open(a) {
                    format!("Level {} · {seen}/{total} creatures defeated", a.rec_lvl)
                } else {
                    a.req_quest
                        .as_ref()
                        .and_then(|id| DATA.quests.iter().find(|q| q.id == *id))
                        .map_or_else(
                            || "Locked by quest".into(),
                            |q| format!("Requires {}", q.name),
                        )
                };
                panel()
                    .w(px(203.))
                    .child(row().child(icon(&a.icon, GOLD, 24.)).child(a.name.clone()))
                    .child(label(description))
                    .children(
                        (p.race().home.as_deref() == Some(a.id.as_str()))
                            .then(|| label("Homeland")),
                    )
                    .children(
                        (p.race().rival.as_deref() == Some(a.id.as_str()))
                            .then(|| label("Rival land")),
                    )
                    .children(
                        a.dungeon
                            .as_ref()
                            .and_then(|id| DATA.dungeons.iter().find(|d| d.id == *id))
                            .map(|d| {
                                label(format!(
                                    "{} · {}",
                                    d.name,
                                    if p.dungeons_by.get(&d.id).is_some_and(|&n| n > 0) {
                                        "Cleared"
                                    } else {
                                        "Dungeon"
                                    }
                                ))
                            }),
                    )
                    .children(a.bosses.iter().filter_map(|id| {
                        DATA.monster(id).map(|b| {
                            label(format!(
                                "{} · {}",
                                b.name,
                                if p.bestiary.get(id).is_some_and(|&n| n > 0) {
                                    "Defeated"
                                } else {
                                    "World boss"
                                }
                            ))
                        })
                    }))
                    .children(marks.map(|marks| {
                        label(
                            marks
                                .iter()
                                .map(|(m, n)| m.label(*n))
                                .collect::<Vec<_>>()
                                .join(" · "),
                        )
                    }))
                    .child(nav(
                        cx,
                        format!("region-{}", a.id),
                        "View region",
                        &path,
                        here == Some(&a.id),
                    ))
            })))
    }
}
fn visible(at: [f32; 2]) -> bool {
    (0.06..=0.94).contains(&at[0]) && (0.02..=0.91).contains(&at[1])
}
fn pin(at: [f32; 2], width: f32) -> Div {
    div()
        .absolute()
        .left(relative(at[0]))
        .top(relative(at[1]))
        .w(px(width))
        .ml(px(-width / 2.))
        .mt(px(-20.))
}
fn map_button(
    cx: &Context<GameShell>,
    id: &'static str,
    title: &'static str,
    ready: bool,
    apply: impl Fn(&mut Camera) + 'static,
) -> Stateful<Div> {
    button(cx, id, title, ready, false, move |ui, _, cx| {
        apply(&mut ui.world_map.camera);
        cx.notify();
    })
}
fn current_area(p: &Player) -> Option<&'static Area> {
    let Some(Activity::Combat(f)) = &p.activity else {
        return None;
    };
    if !matches!(
        f.kind,
        FightKind::Area | FightKind::Boss | FightKind::Dungeon
    ) {
        return None;
    }
    area_of(&f.target)
}

fn focus_area(p: &Player) -> &'static Area {
    let next = p
        .next_goal()
        .and_then(|goal| goal.route.strip_prefix("/combat/"))
        .and_then(|id| DATA.areas.iter().find(|area| area.id == id));
    current_area(p)
        .or(next)
        .or_else(|| DATA.areas.iter().rev().find(|area| p.area_open(area)))
        .unwrap_or(&DATA.areas[0])
}
pub(super) fn area_of(id: &str) -> Option<&'static Area> {
    DATA.area_of(id)
        .or_else(|| {
            DATA.echoes
                .bosses
                .iter()
                .find(|e| e.monster.id == id)
                .and_then(|e| DATA.area_of(&e.echo_of))
        })
        .or_else(|| {
            DATA.dungeons
                .iter()
                .find(|d| d.boss.id == id)
                .and_then(|d| DATA.area_of(&d.id))
        })
}
fn progress(p: &Player, a: &Area) -> (usize, usize) {
    (
        a.monsters
            .iter()
            .filter(|m| p.bestiary.get(&m.id).is_some_and(|&n| n > 0))
            .count(),
        a.monsters.len(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_keeps_an_anchor_fixed_until_the_edge_and_pan_stays_on_the_map() {
        let mut c = Camera::default();
        c.zoom_at(2., [0.65, 0.35]);
        let p = c.project([0.65, 0.35]);
        assert!((p[0] - 0.65).abs() < 1e-6 && (p[1] - 0.35).abs() < 1e-6);
        c.pan([-10., 10.]);
        assert_eq!(c.center, [0.25, 0.75]);
        c.zoom_at(0.1, [0.5; 2]);
        assert_eq!((c.zoom, c.center), (1., [0.5; 2]));
    }
}
