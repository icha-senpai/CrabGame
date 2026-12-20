//! Plot hourly samples at their wall-clock positions. The table, cursor and
//! previous/next sample controls all inspect the same sequence.
use super::{
    GameShell, button, column, heading, label, panel, row, stats_view::stat_line, theme::*,
};
use crabgame_engine::{Player, calendar::Calendar, records::Rate};
use gpui::{
    Bounds, Context, Div, PathBuilder, Pixels, Point, Rgba, Role, Window, canvas, div, point,
    prelude::*, px,
};
use std::{cell::Cell, rc::Rc};

#[derive(Default)]
pub(super) struct CursorState {
    hover: Option<(Rate, i64)>,
    pinned: Option<(Rate, i64)>,
}

struct Plot {
    data: Vec<(i64, f64)>,
    from: i64,
    to: i64,
    peak: f64,
    scale: f64,
}

#[derive(Clone, Copy)]
struct PlotColors {
    grid: Rgba,
    cursor: Rgba,
    series: Rgba,
}

impl Plot {
    fn new(data: Vec<(i64, f64)>) -> Option<Self> {
        let from = data.first()?.0;
        let to = data.last()?.0;
        if from >= to {
            return None;
        }
        let peak = data.iter().map(|(_, value)| *value).fold(0., f64::max);
        Some(Self {
            data,
            from,
            to,
            peak,
            scale: nice_max(peak),
        })
    }

    fn x(&self, at: i64) -> f32 {
        ((at - self.from) as f64 / (self.to - self.from) as f64) as f32
    }

    fn nearest(&self, x: f32) -> usize {
        let i = self.data.partition_point(|(at, _)| self.x(*at) < x);
        if i == 0
            || i == self.data.len()
            || x - self.x(self.data[i - 1].0) <= self.x(self.data[i].0) - x
        {
            i.saturating_sub(1)
        } else {
            i
        }
    }

    fn find(&self, at: i64) -> Option<usize> {
        self.data.binary_search_by_key(&at, |point| point.0).ok()
    }
}

impl GameShell {
    pub(super) fn rate_chart(&self, p: &Player, metric: Rate, cx: &Context<Self>) -> Div {
        let name = metric.label();
        let card = panel().child(heading(name));
        let Some(plot) = Plot::new(p.rate_history(metric)).map(Rc::new) else {
            return card.child(label("Not enough samples to draw a chart yet."));
        };
        let opened = self.stats_table == Some(metric);
        let last = plot.data.len() - 1;
        let locate = |cursor: Option<(Rate, i64)>| {
            cursor
                .filter(|(rate, _)| *rate == metric)
                .and_then(|(_, at)| plot.find(at))
        };
        let selected = locate(self.stats_cursor.hover).or_else(|| locate(self.stats_cursor.pinned));
        let point = selected.unwrap_or(last);
        let bounds = Rc::new(Cell::new(None));
        let paint_plot = Rc::clone(&plot);
        // Canvas paints later, outside the shell's palette scope.
        let colors = PlotColors {
            grid: rgb(BORDER),
            cursor: rgb(MUTED),
            series: rgb(GOLD),
        };
        let move_plot = Rc::clone(&plot);
        let move_bounds = Rc::clone(&bounds);
        let graph = div()
            .id(format!("stats-plot:{name}"))
            .role(Role::Group)
            .aria_label(format!("{name} history chart"))
            .on_mouse_move(cx.listener(move |ui, event: &gpui::MouseMoveEvent, _, cx| {
                let Some(b): Option<Bounds<Pixels>> = move_bounds.get() else {
                    return;
                };
                let width = b.size.width - px(4.);
                if width <= px(0.) {
                    return;
                }
                let index = move_plot.nearest((event.position.x - b.left() - px(2.)) / width);
                let hover = Some((metric, move_plot.data[index].0));
                if ui.stats_cursor.hover != hover {
                    ui.stats_cursor.hover = hover;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(move |ui, inside, _, cx| {
                if !inside
                    && ui
                        .stats_cursor
                        .hover
                        .is_some_and(|(rate, _)| rate == metric)
                {
                    ui.stats_cursor.hover = None;
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    move |b, _, _| bounds.set(Some(b)),
                    move |b, (), window, _| paint(&paint_plot, b, selected, colors, window),
                )
                .w_full()
                .h(px(86.)),
            );
        let (at, value) = plot.data[point];
        let summary = if selected.is_some() {
            format!("{} · {value:.1} / hour", sample_time(&p.calendar, at))
        } else {
            format!("Latest: {value:.0} · Peak: {:.0}", plot.peak)
        };
        let move_pick = |step: isize, title| {
            let index = point.saturating_add_signed(step).min(last);
            let at = plot.data[index].0;
            button(
                cx,
                format!("stats-step:{name}:{step}"),
                title,
                point != index,
                false,
                move |ui, _, cx| {
                    ui.stats_cursor.hover = None;
                    ui.stats_cursor.pinned = Some((metric, at));
                    cx.notify();
                },
            )
            .aria_label(format!(
                "{} {name} sample",
                if step < 0 { "Earlier" } else { "Later" }
            ))
        };
        card.child(stat_line(
            &format!("Scale 0–{:.0}", plot.scale),
            format!("{} samples", plot.data.len()),
        ))
        .child(graph)
        .child(label(summary))
        .child(
            row()
                .child(move_pick(-1, "Earlier"))
                .child(move_pick(1, "Later")),
        )
        .child(button(
            cx,
            format!("stats-table:{name}"),
            format!("{} {name} data", if opened { "Hide" } else { "Show" }),
            true,
            opened,
            move |ui, _, cx| {
                ui.stats_table = (!opened).then_some(metric);
                cx.notify();
            },
        ))
        .children(opened.then(|| {
            column().children(plot.data.iter().rev().map(|&(at, value)| {
                stat_line(&sample_time(&p.calendar, at), format!("{value:.1}"))
            }))
        }))
    }
}

fn sample_time(calendar: &Calendar, at: i64) -> String {
    let minute = (at.div_euclid(60_000) + i64::from(calendar.offset_minutes)).rem_euclid(1440);
    let second = at.div_euclid(1000).rem_euclid(60);
    format!(
        "{} {:02}:{:02}:{second:02}",
        calendar.local_day(at),
        minute / 60,
        minute % 60
    )
}

fn nice_max(v: f64) -> f64 {
    if v <= 0. {
        return 1.;
    }
    let scale = 10_f64.powf(v.log10().floor());
    [1., 2., 2.5, 5., 10.]
        .into_iter()
        .map(|b| b * scale)
        .find(|b| *b >= v)
        .unwrap_or(v)
}

fn paint(
    plot: &Plot,
    bounds: Bounds<Pixels>,
    cursor: Option<usize>,
    colors: PlotColors,
    window: &mut Window,
) {
    let at = |x, y| {
        point(
            bounds.left() + px(2.) + (bounds.size.width - px(4.)) * x,
            bounds.top() + px(2.) + (bounds.size.height - px(4.)) * (1. - y),
        )
    };
    let pos = |(time, value)| at(plot.x(time), (value / plot.scale) as f32);
    let mut grid = PathBuilder::stroke(px(1.));
    for y in [0., 0.25, 0.5, 0.75, 1.] {
        grid.move_to(at(0., y));
        grid.line_to(at(1., y));
    }
    if let Ok(grid) = grid.build() {
        window.paint_path(grid, colors.grid);
    }
    if let Some(index) = cursor {
        let x = plot.x(plot.data[index].0);
        let mut cross = PathBuilder::stroke(px(1.));
        cross.move_to(at(x, 0.));
        cross.line_to(at(x, 1.));
        if let Ok(cross) = cross.build() {
            window.paint_path(cross, colors.cursor);
        }
    }
    let mut path = PathBuilder::stroke(px(2.));
    path.move_to(pos(plot.data[0]));
    for &sample in &plot.data[1..] {
        path.line_to(pos(sample));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colors.series);
    }
    let Point { x, y } = pos(plot.data[cursor.unwrap_or(plot.data.len() - 1)]);
    let mut marker = PathBuilder::stroke(px(4.));
    marker.move_to(point(x - px(2.), y));
    marker.line_to(point(x + px(2.), y));
    if let Ok(marker) = marker.build() {
        window.paint_path(marker, colors.series);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_nearest_wall_clock_sample_not_nearest_index() {
        let plot = Plot::new(vec![(0, 2.), (10, 12.), (400, 51.)]).unwrap();
        assert_eq!(plot.nearest(-0.05), 0);
        assert_eq!(plot.nearest(0.24), 1);
        assert_eq!(plot.nearest(0.70), 2);
        assert_eq!(plot.nearest(1.05), 2);
        assert_eq!(plot.find(10), Some(1));
        assert_eq!(plot.scale, 100.);
        assert!(Plot::new(vec![(1, 3.)]).is_none());
    }
}
