//! The To do view: a small form on the left, the list by date on the right.

use crate::{
    app::{Act, day, due, plural, quiet, show_text_day, text_button, web_link},
    pixel::{self, Look, PLAIN, WARM},
    scout::{card, wrapped},
    theme,
};
use chrono::{Days, NaiveDate};
use eframe::egui::{
    self, Align, CursorIcon, Key, Layout, Margin, Rect, RichText, ScrollArea, Sense, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};
use shot_map::data::{Data, Todo};

#[derive(Default)]
pub struct Todos {
    text: String,
    due: String,
    show_done: bool,
    /// The to-do whose details are showing.
    open: Option<String>,
    /// Until the person picks one, the first is open.
    chosen: bool,
    /// A new step for that one.
    step: String,
    /// Back to the text field after adding one, to write the next.
    focus: bool,
}

const LONGEST: usize = 200;

/// The date as typed: nothing, a day, or a mistake.
fn typed_day(text: &str) -> Result<Option<String>, ()> {
    match text.trim() {
        "" => Ok(None),
        text => day(text).map(|d| Some(d.to_string())).ok_or(()),
    }
}

/// The open ones in groups, each by date.
fn groups(todos: &[Todo], today: NaiveDate) -> [(&'static str, Vec<&Todo>); 4] {
    let mut out = ["Late", "This week", "Later", "No date"].map(|name| (name, vec![]));
    let mut open: Vec<_> = todos.iter().filter(|t| t.done.is_none()).collect();
    let date = |t: &Todo| t.due.as_deref().and_then(day);
    open.sort_by_key(|t| date(t));
    for todo in open {
        let group = match date(todo).map(|d| (d - today).num_days()) {
            Some(..=-1) => 0,
            Some(0..=7) => 1,
            Some(_) => 2,
            None => 3,
        };
        out[group].1.push(todo);
    }
    out
}

impl Todos {
    #[cfg(debug_assertions)]
    pub fn open_done(&mut self) {
        self.show_done = true;
    }

    pub fn show(&mut self, ui: &mut Ui, area: Rect, data: Option<&Data>, acts: &mut Vec<Act>) {
        ui.painter().rect_filled(area, 0.0, theme::PANEL);
        let today = chrono::Local::now().date_naive();
        let width = (area.width() * 0.27).clamp(270.0, 330.0).round();
        let side = Rect::from_min_size(area.min, vec2(width, area.height())).shrink(16.0);
        pixel::panel(ui, side, theme::SHADE);
        let builder = UiBuilder::new()
            .id_salt("new to-do")
            .max_rect(side.shrink2(vec2(16.0, 14.0)));
        ui.scope_builder(builder, |ui| {
            ui.add_enabled_ui(data.is_some(), |ui| self.form(ui, today, acts));
        });

        let min = pos2(area.left() + width + 4.0, area.top() + 16.0);
        let main = Rect::from_min_max(min, area.max - vec2(8.0, 0.0));
        ui.scope_builder(UiBuilder::new().id_salt("to-dos").max_rect(main), |ui| {
            let todos = data.map_or(&[][..], |d| &d.todos);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                self.list(ui, todos, today, acts);
                ui.add_space(16.0);
            });
        });
    }

    fn form(&mut self, ui: &mut Ui, today: NaiveDate, acts: &mut Vec<Act>) {
        ui.label(RichText::new("New to-do").font(theme::pixel(theme::TITLE)));
        ui.add_space(4.0);
        let what = ui.add(field(&mut self.text, "What needs doing?").char_limit(LONGEST));
        if std::mem::take(&mut self.focus) {
            what.request_focus();
        }
        ui.add_space(8.0);
        quiet(ui, "By when? You can leave it empty.");
        let when = ui.add(field(&mut self.due, "2027-01-31").char_limit(10));
        ui.horizontal_wrapped(|ui| {
            for (name, days) in [("Today", 0), ("Tomorrow", 1), ("In a week", 7)] {
                let date = (today + Days::new(days)).to_string();
                let on = self.due.trim() == date;
                let look = if on { WARM } else { PLAIN };
                if pixel::button(ui, name, look, on).clicked() {
                    self.due = if on { String::new() } else { date };
                }
            }
        });
        let due = typed_day(&self.due);
        // Half a date is not a mistake yet.
        if due.is_err() && !when.has_focus() {
            wrapped(ui, "Write the day like 2027-01-31.", theme::PINK);
        }
        ui.add_space(10.0);
        let ready = !self.text.trim().is_empty() && due.is_ok();
        let enter =
            (what.lost_focus() || when.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
        let add = ui.add_enabled_ui(ready, |ui| pixel::button(ui, "Add", WARM, false).clicked());
        if let (true, Ok(due)) = (ready && (enter || add.inner), due) {
            acts.push(Act::AddTodo(self.text.trim().to_owned(), due));
            (self.text, self.due) = Default::default();
            self.focus = true;
        }
    }

    fn list(&mut self, ui: &mut Ui, todos: &[Todo], today: NaiveDate, acts: &mut Vec<Act>) {
        let open = todos.iter().filter(|t| t.done.is_none()).count();
        let title = match open {
            0 if todos.is_empty() => "Nothing here yet".to_owned(),
            0 => "All done!".to_owned(),
            n => plural(n, "thing to do", "things to do"),
        };
        let color = if open == 0 && !todos.is_empty() {
            theme::MINT
        } else {
            theme::TEXT
        };
        ui.label(
            RichText::new(title)
                .font(theme::pixel(theme::BIG))
                .color(color),
        );
        if todos.is_empty() {
            quiet(ui, "Add the first one on the left, or ask Claude to.");
        }
        let groups = groups(todos, today);
        if !self.chosen {
            let first = groups.iter().flat_map(|(_, group)| group).next();
            self.open = first.map(|t| t.id.clone());
        }
        for (name, group) in groups {
            if group.is_empty() {
                continue;
            }
            ui.add_space(8.0);
            let color = if name == "Late" {
                theme::PINK
            } else {
                theme::QUIET
            };
            ui.label(
                RichText::new(name)
                    .font(theme::pixel(theme::TITLE))
                    .color(color),
            );
            for todo in group {
                self.item(ui, todo, today, acts);
            }
        }
        let mut done: Vec<_> = todos.iter().filter(|t| t.done.is_some()).collect();
        if done.is_empty() {
            return;
        }
        done.sort_by(|a, b| b.done.cmp(&a.done));
        ui.add_space(10.0);
        let name = if self.show_done { "Hide" } else { "Show" };
        if text_button(ui, &format!("{name} {} done", done.len())).clicked() {
            self.show_done = !self.show_done;
        }
        if self.show_done {
            for todo in done {
                self.item(ui, todo, today, acts);
            }
        }
    }
}

/// "About 1 h 30 min"
fn about(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("About {m} min"),
        (h, 0) => format!("About {h} h"),
        (h, m) => format!("About {h} h {m} min"),
    }
}

impl Todos {
    fn item(&mut self, ui: &mut Ui, todo: &Todo, today: NaiveDate, acts: &mut Vec<Act>) {
        const BOX: f32 = 28.0;
        let done = todo.done.is_some();
        let open = self.open.as_ref() == Some(&todo.id);
        card(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (id, place) = ui.allocate_space(vec2(BOX, BOX));
                let fill = if done { theme::MINT } else { theme::RAISED };
                if pixel::check_box(ui, place, id, &todo.text, fill, done).clicked() {
                    acts.push(Act::DoTodo(todo.id.clone(), !done));
                }
                ui.add_space(6.0);
                let room = (ui.available_width() - 150.0).max(80.0);
                ui.allocate_ui(vec2(room, BOX), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(room);
                        ui.add_space(3.0);
                        let color = if done { theme::QUIET } else { theme::TEXT };
                        let text = RichText::new(&todo.text).font(theme::pixel(theme::BODY));
                        let label = egui::Label::new(text.color(color)).wrap();
                        let title = ui.add(label.sense(Sense::click()));
                        let mut turn = title.on_hover_cursor(CursorIcon::PointingHand).clicked();
                        if let Some(note) = todo.note.as_deref().filter(|n| !n.trim().is_empty()) {
                            wrapped(ui, note, theme::QUIET);
                        }
                        let ticked = todo.steps.iter().filter(|s| s.done).count();
                        let mut facts = vec![];
                        if !todo.steps.is_empty() {
                            facts.push(format!("{ticked} of {} steps", todo.steps.len()));
                        }
                        facts.extend(todo.minutes.filter(|m| *m > 0).map(about));
                        ui.horizontal_wrapped(|ui| {
                            let name = if open { "Hide details" } else { "Details" };
                            turn |= text_button(ui, name).clicked();
                            if !facts.is_empty() {
                                ui.add_space(6.0);
                                quiet(ui, &facts.join(", ").replace(", About", ", about"));
                            }
                        });
                        if turn {
                            self.open = (!open).then(|| todo.id.clone());
                            self.chosen = true;
                            self.step.clear();
                        }
                        if open {
                            self.details(ui, todo, acts);
                        }
                    });
                });
                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                    ui.add_space(3.0);
                    if let Some(when) = &todo.done {
                        let text = format!("Done {}", show_text_day(when, today));
                        ui.label(theme::read(text).color(theme::MINT));
                        // Only here, so a slip never loses something still open.
                        if text_button(ui, "Remove").clicked() {
                            acts.push(Act::DropTodo(todo.id.clone()));
                        }
                    } else if let Some(text) = &todo.due {
                        let (text, color) = day(text)
                            .map_or_else(|| (text.clone(), theme::QUIET), |d| due(d, today));
                        ui.label(theme::read(text).color(color));
                    }
                });
            });
        });
    }

    fn details(&mut self, ui: &mut Ui, todo: &Todo, acts: &mut Vec<Act>) {
        const BOX: f32 = 22.0;
        ui.add_space(6.0);
        for (n, step) in todo.steps.iter().enumerate() {
            ui.horizontal_top(|ui| {
                let (id, place) = ui.allocate_space(vec2(BOX, BOX));
                let fill = if step.done { theme::MINT } else { theme::EDGE };
                if pixel::check_box(ui, place, id, &step.text, fill, step.done).clicked() {
                    let text = step.text.clone();
                    acts.push(Act::TodoStep(todo.id.clone(), n, text, !step.done));
                }
                ui.add_space(4.0);
                let color = if step.done { theme::QUIET } else { theme::TEXT };
                wrapped(ui, &step.text, color);
            });
            ui.add_space(3.0);
        }
        if todo.done.is_none() {
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 100.0).min(360.0);
                let field = field(&mut self.step, "Add a step").char_limit(LONGEST);
                let field = ui.add(field.desired_width(width));
                let ready = !self.step.trim().is_empty();
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let add =
                    ui.add_enabled_ui(ready, |ui| pixel::button(ui, "Add", PLAIN, false).clicked());
                if ready && (enter || add.inner) {
                    let text = std::mem::take(&mut self.step).trim().to_owned();
                    acts.push(Act::AddStep(todo.id.clone(), text));
                    field.request_focus();
                }
            });
        }
        if let Some(link) = web_link(todo.link.as_deref()) {
            let site = link.split('/').nth(2).unwrap_or(link);
            let site = site.strip_prefix("www.").unwrap_or(site);
            let look = Look {
                text: theme::SKY,
                ..PLAIN
            };
            ui.add_space(4.0);
            let button = pixel::button(ui, &format!("Open {site}"), look, false);
            if button.on_hover_text(link).clicked() {
                acts.push(Act::Open(link.to_owned()));
            }
        }
        ui.add_space(4.0);
    }
}

fn field<'a>(text: &'a mut String, hint: &'static str) -> TextEdit<'a> {
    TextEdit::singleline(text)
        .hint_text(RichText::new(hint).color(theme::QUIET))
        .background_color(theme::RAISED)
        .margin(Margin::symmetric(10, 8))
        .desired_width(f32::INFINITY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_go_by_date_and_leave_out_what_is_done() {
        let todos: Vec<Todo> = serde_json::from_value(serde_json::json!([
            {"text": "none"},
            {"text": "odd", "due": "soon"},
            {"text": "eighth", "due": "2026-01-28"},
            {"text": "seventh", "due": "2026-01-27"},
            {"text": "today", "due": "2026-01-20"},
            {"text": "late", "due": "2026-01-19"},
            {"text": "finished", "due": "2026-01-19", "done": "2026-01-20"}
        ]))
        .unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 1, 20).unwrap();
        let got = groups(&todos, today).map(|(_, g)| {
            let names: Vec<_> = g.iter().map(|t| t.text.as_str()).collect();
            names.join(" ")
        });
        assert_eq!(got, ["late", "today seventh", "eighth", "none odd"]);
    }

    #[test]
    fn times_read_well() {
        assert_eq!(
            [5, 60, 90].map(about),
            ["About 5 min", "About 1 h", "About 1 h 30 min"]
        );
    }

    #[test]
    fn a_typed_day_is_real_or_empty() {
        assert_eq!(typed_day("  "), Ok(None));
        assert_eq!(typed_day("2026-02-28"), Ok(Some("2026-02-28".into())));
        assert!(typed_day("2026-02-30").is_err() && typed_day("tomorrow").is_err());
    }

    #[test]
    fn typing_and_enter_adds_one() {
        use eframe::egui::{Context, Event, Modifiers, RawInput};
        let ctx = Context::default();
        theme::install(&ctx);
        let data: Data = serde_json::from_str(include_str!("../assets/sample.json")).unwrap();
        let mut view = Todos {
            due: "2026-02-28".into(),
            focus: true,
            ..Default::default()
        };
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 748.0));
        let enter = Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut acts = vec![];
        for events in [
            vec![],
            vec![],
            vec![Event::Text(" Pack ".into())],
            vec![enter],
            vec![],
        ] {
            let input = RawInput {
                screen_rect: Some(area),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| view.show(ui, area, Some(&data), &mut acts));
            out.textures_delta.clear();
        }
        let [Act::AddTodo(text, due)] = &acts[..] else {
            panic!("{} things happened", acts.len());
        };
        assert_eq!(
            (text.as_str(), due.as_deref()),
            ("Pack", Some("2026-02-28"))
        );
        assert!(view.text.is_empty() && view.due.is_empty());
    }
}
