use super::{game::nav, *};
use crate::assets::{MAP_LAND, MAP_ROADS};
use crabgame_engine::{
    Activity, FightKind,
    catalog::{Area, DATA, Objective},
    guilds::Goal,
};
use gpui::{
    Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, ScrollEvent, canvas,
    relative,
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
    drag: Option<Point<Pixels>>,
}

impl GameShell {
    pub(super) fn world(&self, p: &Player, cx: &Context<Self>) -> Div {
        let view = &self.world_map;
        let m = &DATA.world;
        let camera = view.camera;
        let left = camera.project([0., 0.]);
        let normalize = |x, y| [x / m.width, y / m.height];
        let here = current_area(p).map(|a| a.id.as_str());
        let bounds = view.bounds.clone();
        let art = |path, tint| {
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
            .aspect_ratio(m.width / m.height)
            .flex_shrink_0()
            .overflow_hidden()
            .rounded_lg()
            .bg(rgb(INSET))
            .border_1()
            .border_color(rgb(BORDER))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|ui, e: &MouseDownEvent, _, cx| {
                    ui.world_map.drag = Some(e.position);
                    cx.stop_propagation();
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|ui, _, _, _| ui.world_map.drag = None),
            )
            .on_mouse_move(cx.listener(|ui, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Middle) {
                    ui.world_map.drag = None;
                    return;
                }
                let view = &mut ui.world_map;
                if let Some(prev) = view.drag.replace(e.position)
                    && let Some(b) = view.bounds.get()
                {
                    let delta = prev - e.position;
                    view.camera
                        .pan([delta.x / b.size.width, delta.y / b.size.height]);
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|ui, e: &ScrollEvent, _, cx| {
                if !e.modifiers.control {
                    return;
                }
                if let Some(b) = ui.world_map.bounds.get() {
                    let at = e.position - b.origin;
                    let anchor = [at.x / b.size.width, at.y / b.size.height];
                    let units = e.delta.pixel_delta(px(24.)).y / px(110.);
                    ui.world_map.camera.zoom_at(1.3_f32.powf(units), anchor);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(art(MAP_LAND, HIGHLIGHT))
            .child(art(MAP_ROADS, BORDER))
            .children(DATA.areas.iter().filter_map(|a| {
                let at = camera.project(normalize(a.x, a.y));
                if !visible(at) {
                    return None;
                }
                let path = format!("/combat/{}", a.id);
                let open = p.area_open(a);
                let active = here == Some(a.id.as_str());
                let (seen, total) = progress(p, a);
                let glyph = if open { a.icon.as_str() } else { "padlock" };
                let label_text = if open {
                    format!(
                        "{} · Level {} · {seen}/{total} creatures",
                        a.name, a.rec_lvl
                    )
                } else {
                    format!("{} · Locked by quest", a.name)
                };
                Some(
                    pin(at, 104.).child(
                        button(
                            cx,
                            format!("map-{}", a.id),
                            a.name.clone(),
                            true,
                            active,
                            move |ui, _, cx| ui.go(&path, cx),
                        )
                        .role(Role::Link)
                        .aria_label(label_text)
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
                        })),
                    ),
                )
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
                            move |ui, _, cx| ui.go(&l.to, cx),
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
        column().child(heading("World map"))
            .child(row()
                .child(map_button(cx,"zoom-in","Zoom in",camera.zoom<3.6,|c|c.zoom_at(1.3,[0.5;2])))
                .child(map_button(cx,"zoom-out","Zoom out",camera.zoom>1.,|c|c.zoom_at(1./1.3,[0.5;2])))
                .child(map_button(cx,"show-all","Show all",true,|c|*c=Camera::default()))
                .children(current_area(p).map(|a|{
                    let center=normalize(a.x,a.y);
                    map_button(cx,"map-to-hero","Focus current encounter",true,move |c|{c.zoom=2.;c.center=center;c.clamp();})
                }))
                .children([("Pan left",[-0.30,0.]),("Pan right",[0.30,0.]),("Pan up",[0.,-0.30]),("Pan down",[0.,0.30])]
                    .into_iter().map(|(name,delta)|map_button(cx,name,name,camera.zoom>1.,move|c|c.pan(delta)))))
            .child(label("Ctrl + scroll to zoom · Middle-button drag to pan · Use the region list for direct access"))
            .child(board)
            .child(heading("Regions"))
            .child(row().items_start().children(DATA.areas.iter().map(|a| {
                let path=format!("/combat/{}",a.id);
                let (seen,total)=progress(p,a);
                let marks=work(p,a);
                let description=if p.area_open(a) {format!("Level {} · {seen}/{total} creatures defeated",a.rec_lvl)}
                    else{a.req_quest.as_ref().and_then(|id|DATA.quests.iter().find(|q|q.id==*id)).map_or_else(||"Locked by quest".into(),|q|format!("Requires {}",q.name))};
                panel().w(px(203.))
                    .child(row().child(icon(&a.icon,GOLD,24.)).child(a.name.clone()))
                    .child(label(description))
                    .children(a.dungeon.as_ref().and_then(|id|DATA.dungeons.iter().find(|d|d.id==*id)).map(|d|
                        label(format!("{} · {}", d.name, if p.dungeons_by.get(&d.id).is_some_and(|&n|n>0) {"Cleared"}else{"Dungeon"}))))
                    .children(a.bosses.iter().filter_map(|id|DATA.monster(id).map(|b|
                        label(format!("{} · {}",b.name,if p.bestiary.get(id).is_some_and(|&n|n>0) {"Defeated"}else{"World boss"})))))
                    .children((!marks.is_empty()).then(||label(marks.join(" · "))))
                    .child(nav(cx,format!("region-{}",a.id),"View region",&path,here==Some(&a.id)))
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
fn work(p: &Player, a: &Area) -> Vec<&'static str> {
    let in_area = |id: &str| area_of(id).is_some_and(|r| r.id == a.id);
    let mut marks = vec![];
    if p.slayer
        .task
        .as_ref()
        .is_some_and(|t| in_area(&t.offer.monster))
    {
        marks.push("Slayer assignment");
    }
    if DATA
        .quests
        .iter()
        .filter(|q| p.quests.get(&q.id).is_some_and(|s| !s.done))
        .any(|q| {
            q.obj.iter().any(|o| {
                matches!(o,Objective::Kill{monster,..} if in_area(monster)) && {
                    let (got, n) = p.objective(q, o);
                    got < n
                }
            })
        })
    {
        marks.push("Quest objective");
    }
    let unfinished = |t: &crabgame_engine::guilds::Task| {
        matches!(&t.goal,Goal::Kill(id) if in_area(id)) && p.guild_progress(t) < t.target
    };
    if p.guilds
        .contracts
        .iter()
        .any(|c| !c.claimed && unfinished(&c.task))
        || p.guilds
            .affair
            .as_ref()
            .is_some_and(|a| a.active && a.leads.iter().any(unfinished))
    {
        marks.push("Guild work");
    }
    marks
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
