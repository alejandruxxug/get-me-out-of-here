//! The Pathway view: one route to the goal country, step by step, like a quest.

use crate::{
    app::{Act, quiet, show_checked, web_link},
    pixel::{self, CHECK, Look, PLAIN, Squares, WARM},
    scout::{card, wrapped},
    theme,
};
use eframe::egui::{
    self, Align, Color32, CursorIcon, Layout, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder,
    pos2, vec2,
};
use shot_map::{
    data::Data,
    library::{self, Country, Route, Step},
};

#[derive(Default)]
pub struct Pathway {
    /// The country on screen when no file can keep the goal.
    country: Option<String>,
    route: Option<String>,
}

const NOTICE: &str = "General information, not legal advice. Rules change: check the official \
                      link before you act.";

fn finished(route: &Route, done: &[String]) -> usize {
    route.steps.iter().filter(|s| done.contains(&s.id)).count()
}

/// The first step that isn't done.
fn next(route: &Route, done: &[String]) -> Option<usize> {
    route.steps.iter().position(|s| !done.contains(&s.id))
}

impl Pathway {
    pub fn show_country(&mut self, code: &str) {
        self.country = Some(code.to_owned());
        self.route = None;
    }

    pub fn show(&mut self, ui: &mut Ui, area: Rect, data: Option<&Data>, acts: &mut Vec<Act>) {
        let paths = library::pathways();
        ui.painter().rect_filled(area, 0.0, theme::PANEL);
        // The notice is always in sight, whatever is scrolled.
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - 38.0), area.max);
        ui.painter().rect_filled(foot, 0.0, theme::SHADE);
        let checked = show_checked(&paths.checked);
        let text = format!("Checked on {checked}. {NOTICE}");
        let galley = theme::clean(ui, &text, theme::TEXT, foot.width() - 36.0);
        let at = pos2(foot.left() + 18.0, foot.center().y - galley.size().y / 2.0);
        pixel::text(ui, at, galley, theme::TEXT);
        let area = Rect::from_min_max(area.min, pos2(area.right(), foot.top()));

        let done = data.map_or(&[][..], |d| &d.steps_done);
        let goal = data
            .and_then(|d| d.goal.as_deref())
            .or(self.country.as_deref());
        let country = goal.and_then(library::country);
        // Without a choice, open the route the person has already started.
        let route = country.and_then(|c| {
            let chosen = c.routes.iter().find(|r| Some(&r.id) == self.route.as_ref());
            let started = || c.routes.iter().rev().max_by_key(|r| finished(r, done));
            chosen.or_else(started)
        });

        let width = (area.width() * 0.27).clamp(270.0, 330.0).round();
        let side = Rect::from_min_size(area.min, vec2(width, area.height())).shrink(16.0);
        pixel::panel(ui, side, theme::SHADE);
        let mut inside = side.shrink2(vec2(16.0, 14.0));
        // The scroll bar goes in the margin.
        inside.max.x += 11.0;
        let builder = UiBuilder::new().id_salt("where").max_rect(inside);
        ui.scope_builder(builder, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 11.0);
                self.choose(ui, country, route, done, acts);
            });
        });

        let min = pos2(area.left() + width + 4.0, area.top() + 16.0);
        let main = Rect::from_min_max(min, area.max - vec2(8.0, 0.0));
        ui.scope_builder(UiBuilder::new().id_salt("quest").max_rect(main), |ui| {
            let Some(route) = route else {
                ui.add_space(20.0);
                let (title, text) = if paths.countries.is_empty() {
                    (
                        "No pathways yet",
                        "The steps come with the app, and this version has none.",
                    )
                } else if country.is_some() {
                    (
                        "No routes yet",
                        "There are no steps for this country in this version.",
                    )
                } else {
                    (
                        "Where to?",
                        "Pick a goal country on the left to see the way there.",
                    )
                };
                ui.label(RichText::new(title).font(theme::pixel(theme::TITLE)));
                wrapped(ui, text, theme::QUIET);
                return;
            };
            // A new route starts at its top.
            ScrollArea::vertical()
                .id_salt(&route.id)
                .auto_shrink(false)
                .show(ui, |ui| {
                    quest(ui, route, done, acts);
                    ui.add_space(16.0);
                });
        });
    }

    /// The left column: the goal country and its routes.
    fn choose(
        &mut self,
        ui: &mut Ui,
        country: Option<&Country>,
        route: Option<&Route>,
        done: &[String],
        acts: &mut Vec<Act>,
    ) {
        ui.label(RichText::new("Goal country").font(theme::pixel(theme::TITLE)));
        ui.add_space(4.0);
        let countries = &library::pathways().countries;
        if countries.is_empty() {
            quiet(ui, "None to pick yet.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for option in countries {
                let on = country.is_some_and(|c| c.code == option.code);
                let look = if on { WARM } else { PLAIN };
                if pixel::button(ui, &option.name, look, on).clicked() && !on {
                    acts.push(Act::Goal(option.code.clone()));
                    self.route = None;
                }
            }
        });
        let Some(country) = country else { return };
        if !country.summary.is_empty() {
            ui.add_space(4.0);
            wrapped(ui, &country.summary, theme::TEXT);
        }
        ui.add_space(14.0);
        ui.label(RichText::new("Route").font(theme::pixel(theme::TITLE)));
        ui.add_space(4.0);
        for option in &country.routes {
            let on = route.is_some_and(|r| r.id == option.id);
            if route_button(ui, option, finished(option, done), on) {
                self.route = Some(option.id.clone());
            }
        }
    }
}

/// A wide button with the name, who it is for and how far it got.
fn route_button(ui: &mut Ui, route: &Route, finished: usize, on: bool) -> bool {
    let width = ui.available_width() - 8.0;
    let color = if on { theme::INK } else { theme::TEXT };
    let layout = |text: String, font, color| {
        let mut job = egui::text::LayoutJob::simple(text, font, color, width - 24.0);
        // The whole text is on the right once the route is picked.
        job.wrap.max_rows = 2;
        ui.painter().layout_job(job)
    };
    let name = layout(route.name.clone(), theme::pixel(theme::BODY), color);
    let who = if finished > 0 {
        format!("{finished} of {} steps done", route.steps.len())
    } else {
        route.who.clone()
    };
    let quiet = if on { theme::INK } else { theme::QUIET };
    let who = layout(who, egui::FontId::proportional(theme::READ), quiet);
    let size = vec2(width, (name.size().y + who.size().y + 20.0).ceil());
    let (id, place) = ui.allocate_space(size);
    // The button draws the box; the two texts go on top.
    let look = Look {
        fill: if on { theme::WARM } else { theme::RAISED },
        ..PLAIN
    };
    let response = pixel::button_at(ui, place, id, "", look, on);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, on, route.name.clone())
    });
    let at = place.min + vec2(12.0, 9.0);
    let below = at + vec2(0.0, name.size().y + 1.0);
    pixel::text(ui, at, name, color);
    pixel::text(ui, below, who, quiet);
    response.clicked()
}

fn quest(ui: &mut Ui, route: &Route, done: &[String], acts: &mut Vec<Act>) {
    let title = RichText::new(&route.name).font(theme::pixel(theme::BIG));
    ui.add(egui::Label::new(title).wrap());
    if !route.who.is_empty() {
        wrapped(ui, &format!("For: {}", route.who), theme::QUIET);
    }
    if !route.leads_to.is_empty() {
        wrapped(ui, &format!("Leads to: {}", route.leads_to), theme::QUIET);
    }
    ui.add_space(6.0);
    let count = finished(route, done);
    progress(ui, count, route.steps.len());
    ui.add_space(8.0);

    let next = next(route, done);
    card(ui, |ui| match next {
        Some(n) => {
            let step = &route.steps[n];
            let label = format!("Next step, {} of {}", n + 1, route.steps.len());
            ui.label(
                RichText::new(label)
                    .font(theme::pixel(theme::BODY))
                    .color(theme::WARM),
            );
            let title = RichText::new(&step.title).font(theme::pixel(theme::BIG));
            ui.add(egui::Label::new(title).wrap());
            wrapped(ui, &step.plain, theme::TEXT);
            facts(ui, step);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if pixel::button(ui, "Mark as done", WARM, false).clicked() {
                    acts.push(Act::Step(step.id.clone(), true));
                }
                official(ui, step, acts);
            });
        }
        None => {
            let text = if route.steps.is_empty() {
                "No steps yet"
            } else {
                "Every step is done!"
            };
            ui.label(
                RichText::new(text)
                    .font(theme::pixel(theme::BIG))
                    .color(theme::MINT),
            );
        }
    });
    if !route.watch_out.is_empty() {
        card(ui, |ui| {
            ui.horizontal_top(|ui| {
                warning(ui);
                ui.vertical(|ui| {
                    let title = RichText::new("Watch out").font(theme::pixel(theme::TITLE));
                    ui.label(title.color(theme::LAMP));
                    wrapped(ui, &route.watch_out, theme::TEXT);
                });
            });
        });
    }
    ui.add_space(8.0);
    for (n, step) in route.steps.iter().enumerate() {
        let state = if done.contains(&step.id) {
            State::Done
        } else if next == Some(n) {
            State::Next
        } else {
            State::Later
        };
        stop(ui, n, step, state, n + 1 == route.steps.len(), acts);
    }
}

/// A sign with an exclamation mark.
fn warning(ui: &mut Ui) {
    let u = pixel::unit(ui, 3.0);
    let (rect, _) = ui.allocate_exact_size(vec2(12.0 * u, 11.0 * u), Sense::hover());
    let mut squares = Squares::new(u);
    let art = [
        "....yy....",
        "...yyyy...",
        "...ykky...",
        "..yykkyy..",
        "..yykkyy..",
        ".yyykkyyy.",
        ".yyyyyyyy.",
        "yyyykkyyyy",
        "yyyyyyyyyy",
    ];
    squares.sprite(
        pixel::snap(ui, rect.min + vec2(0.0, 4.0)),
        &art,
        |c| match c {
            'y' => Some(theme::LAMP),
            'k' => Some(theme::INK),
            _ => None,
        },
    );
    squares.paint(ui.painter());
}

/// One block per step, like a health bar.
fn progress(ui: &mut Ui, done: usize, all: usize) {
    ui.horizontal(|ui| {
        let text = format!("{done} of {all} steps done");
        let galley = theme::line(ui, &text, theme::BODY, theme::TEXT, 200.0);
        let width = ui.available_width() - galley.size().x - 34.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width.max(60.0), 20.0), Sense::hover());
        let mut squares = Squares::new(pixel::unit(ui, 2.0));
        let u = squares.unit;
        squares.frame(rect, theme::SHADE, theme::SHADE, theme::EDGE);
        let inside = rect.shrink(u * 2.0);
        let block = inside.width() / all.max(1) as f32;
        for n in 0..done {
            let min = pixel::snap(ui, pos2(inside.left() + n as f32 * block, inside.top()));
            let size = vec2((block - u).floor().max(u), inside.height());
            squares.rect(Rect::from_min_size(min, size), theme::MINT);
        }
        squares.paint(ui.painter());
        ui.add_space(4.0);
        ui.label(galley);
    });
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Done,
    Next,
    Later,
}

/// One stop on the path: a checkbox on the trail and everything about the step beside it.
fn stop(ui: &mut Ui, n: usize, step: &Step, state: State, last: bool, acts: &mut Vec<Act>) {
    const BOX: f32 = 34.0;
    let top = ui.cursor().min;
    let content = Rect::from_min_max(
        top + vec2(BOX + 16.0, 0.0),
        ui.max_rect().max - vec2(14.0, 0.0),
    );
    let bottom = ui
        .scope_builder(UiBuilder::new().id_salt(&step.id).max_rect(content), |ui| {
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.add_space(5.0);
                let color = if state == State::Done {
                    theme::QUIET
                } else {
                    theme::TEXT
                };
                let title = RichText::new(format!("{}. {}", n + 1, step.title));
                let title = title.font(theme::pixel(theme::TITLE)).color(color);
                ui.add(egui::Label::new(title).wrap());
                if !step.plain.is_empty() {
                    wrapped(ui, &step.plain, color);
                }
                facts(ui, step);
                ui.add_space(4.0);
                official(ui, step, acts);
                ui.add_space(22.0);
            });
        })
        .response
        .rect
        .bottom();

    let place = Rect::from_min_size(pixel::snap(ui, top), vec2(BOX, BOX));
    let done = state == State::Done;
    let response = ui.interact(
        place,
        ui.scope_id().with(("done", &step.id)),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, done, step.title.clone())
    });
    let mut squares = Squares::new(pixel::unit(ui, 2.0));
    let u = squares.unit;
    if !last {
        let x = place.center().x - u;
        let color = if done {
            theme::MINT.gamma_multiply(0.7)
        } else {
            theme::EDGE
        };
        let mut y = place.bottom() + u * 2.0;
        while y < bottom - u * 3.0 {
            squares.rect(
                Rect::from_min_size(pos2(x, y), vec2(u * 2.0, u * 3.0)),
                color,
            );
            y += u * 6.0;
        }
    }
    let mut fill = match state {
        State::Done => theme::MINT,
        State::Next => theme::WARM,
        State::Later => theme::RAISED,
    };
    if response.hovered() || response.has_focus() {
        fill = fill.lerp_to_gamma(theme::TEXT, 0.25);
    }
    let light = fill.lerp_to_gamma(theme::TEXT, 0.4);
    squares.frame(place, fill, light, fill.lerp_to_gamma(theme::INK, 0.4));
    if done {
        let from = pixel::snap(ui, place.center() - vec2(3.5, 3.5) * u);
        squares.sprite(from, &CHECK, |c| (c == 'x').then_some(theme::INK));
    } else {
        squares.rect(place.shrink(u * 4.0), theme::INK.gamma_multiply(0.45));
    }
    squares.paint(ui.painter());
    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        acts.push(Act::Step(step.id.clone(), !done));
    }
    ui.advance_cursor_after_rect(Rect::from_min_max(top, pos2(content.right(), bottom)));
}

fn facts(ui: &mut Ui, step: &Step) {
    fact(ui, "You need", &step.documents.join("\n"));
    fact(ui, "Cost", step.cost.as_deref().unwrap_or(""));
    fact(ui, "When", step.when.as_deref().unwrap_or(""));
}

fn official(ui: &mut Ui, step: &Step, acts: &mut Vec<Act>) {
    let Some(link) = web_link(Some(&step.source)) else {
        return;
    };
    let site = link.split('/').nth(2).unwrap_or(link);
    let site = site.strip_prefix("www.").unwrap_or(site);
    let look = Look {
        text: theme::SKY,
        ..PLAIN
    };
    let label = format!("Official page: {site}");
    if pixel::button(ui, &label, look, false)
        .on_hover_text(link)
        .clicked()
    {
        acts.push(Act::Open(link.to_owned()));
    }
}

fn fact(ui: &mut Ui, name: &str, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        let label = theme::line(ui, name, theme::BODY, theme::QUIET, 84.0);
        let (at, _) = ui.allocate_exact_size(vec2(84.0, 20.0), Sense::hover());
        pixel::text(ui, at.min, label, Color32::PLACEHOLDER);
        wrapped(ui, text, theme::TEXT);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_step_is_the_first_open_one() {
        let steps = ["a", "b", "c"].map(|id| serde_json::json!({ "id": id, "title": id }));
        let route = serde_json::json!({ "id": "r", "name": "R", "steps": steps });
        let route: Route = serde_json::from_value(route).unwrap();
        let done = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(next(&route, &done(&["a", "c"])), Some(1));
        assert_eq!(finished(&route, &done(&["a", "c", "other"])), 2);
        assert_eq!(next(&route, &done(&["a", "b", "c"])), None);
    }
}
