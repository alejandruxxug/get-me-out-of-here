//! The window: map on the left, numbers and list on the right.

use crate::{
    claude::{self, Ask, Outcome},
    map::{self, City, Click, Clock, Focus, MapView, Scene, Spot, same_name},
    pathway::Pathway,
    pixel::{self, Look, PLAIN, Squares, WARM},
    scout::Scout,
    theme,
    todo::Todos,
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{
    self, Align, Color32, CursorIcon, Key, Margin, Pos2, Rect, Response, RichText, ScrollArea,
    Sense, Stroke, Ui, pos2, vec2,
};
use shot_map::{
    data::{self, Data, FindKind, FindStatus, Shot, Status, Todo, TodoStep},
    library,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const FRAME: Duration = Duration::from_millis(33);
/// Once everything is drawn, the plane and the sea are fine with fewer frames.
const CALM_FRAME: Duration = Duration::from_millis(50);
/// Height of the tabs at the top.
const BAR: f32 = 52.0;
/// "Next up" shows this many rows until it is opened.
const NEXT_ROWS: usize = 3;
/// Room for the scroll bar, right of everything in the panel.
const GUTTER: f32 = 12.0;
const FILTERS: [Status; 6] = [
    Status::Todo,
    Status::Sent,
    Status::Replied,
    Status::Auto,
    Status::Yes,
    Status::No,
];

pub struct Source {
    pub path: Option<PathBuf>,
    /// The person named this file, so its absence is a problem and not a reason for the sample.
    pub chosen: bool,
}

pub struct App {
    source: Source,
    is_sample: bool,
    data: Option<Data>,
    cities: Vec<City>,
    /// What is wrong with the file. Stays until the file can be read again.
    problem: Option<String>,
    /// The answer to the last click, with a page to open. A click on it closes it.
    message: Option<(String, Option<&'static str>)>,
    map: MapView,
    clock: Clock,
    last_frame: Option<f64>,
    view: View,
    scout: Scout,
    pathway: Pathway,
    todos: Todos,
    show_finds: bool,
    spots: Vec<Spot>,
    selected: Option<usize>,
    city: Option<usize>,
    status: Option<Status>,
    project: Option<String>,
    all_next: bool,
    scroll: Option<ScrollTo>,
    changed: Arc<AtomicBool>,
    picture: Option<Picture>,
    #[cfg(debug_assertions)]
    point: Option<Pos2>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Map,
    Todo,
    Scout,
    Pathway,
}

impl View {
    pub fn named(name: &str) -> Option<View> {
        match name {
            "map" => Some(View::Map),
            "todo" => Some(View::Todo),
            "scout" => Some(View::Scout),
            "pathway" => Some(View::Pathway),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ScrollTo {
    List,
    Selected,
}

struct Picture {
    path: PathBuf,
    frames: u32,
    done: Arc<AtomicBool>,
}

/// What a click in the panel asks for. Collected first, done when nothing is borrowed.
pub enum Act {
    View(View),
    Goal(String),
    Step(String, bool),
    Find(String, FindStatus),
    AddTodo(String, Option<String>),
    DoTodo(String, bool),
    DropTodo(String),
    /// The to-do, the step's place and text, and whether it is done.
    TodoStep(String, usize, String, bool),
    AddStep(String, String),
    Dig(String, Option<FindKind>),
    /// Saves a degree that came with the app as a find.
    Keep(usize),
    /// Asks Claude to write the email of a find.
    Write(String),
    /// A find's id, and its subject and email as the person left them.
    Draft(String, String, String),
    /// The person really sent this find.
    Sent(String),
    /// Opens a new email in the mail app.
    Mail(String),
    Copy(String),
    Select(usize),
    Set(usize, Status),
    Status(Status),
    Project(String),
    Open(String),
    Ask(Ask, Option<usize>),
    ShowAll,
    AllNext,
}

fn sample() -> Data {
    serde_json::from_str(include_str!("../assets/sample.json")).expect("sample data")
}

pub fn day(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

pub fn show_day(date: NaiveDate, today: NaiveDate) -> String {
    let format = if date.year() == today.year() {
        "%-d %b"
    } else {
        "%-d %b %Y"
    };
    date.format(format).to_string()
}

/// With the year, for the days when something was checked.
pub fn show_checked(text: &str) -> String {
    day(text).map_or_else(|| text.to_owned(), |d| d.format("%-d %b %Y").to_string())
}

/// The date as people write it, or the text of the file if it is not a date.
pub fn show_text_day(text: &str, today: NaiveDate) -> String {
    day(text).map_or_else(|| text.to_owned(), |d| show_day(d, today))
}

/// (shot, follow-up date): what needs the person first, then follow-ups by date.
fn next_up(shots: &[Shot]) -> Vec<(usize, Option<NaiveDate>)> {
    let mut out: Vec<_> = shots
        .iter()
        .enumerate()
        .filter(|(_, s)| !matches!(s.status, Status::Yes | Status::No))
        .map(|(i, s)| (i, s.follow_up.as_deref().and_then(day)))
        .filter(|(i, date)| shots[*i].status == Status::Todo || date.is_some())
        .collect();
    out.sort_by_key(|(i, date)| {
        (
            shots[*i].status != Status::Todo,
            date.unwrap_or(NaiveDate::MAX),
        )
    });
    out
}

pub fn due(date: NaiveDate, today: NaiveDate) -> (String, Color32) {
    match (date - today).num_days() {
        ..=-1 => (format!("Overdue, {}", show_day(date, today)), theme::PINK),
        0 => ("Today".into(), theme::TEXT),
        1 => ("Tomorrow".into(), theme::TEXT),
        _ => (show_day(date, today), theme::QUIET),
    }
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Links come from the file: only web pages open.
pub fn web_link(link: Option<&str>) -> Option<&str> {
    let link = link?.trim();
    let lower = link.to_ascii_lowercase();
    let web = lower.starts_with("https://") || lower.starts_with("http://");
    (web && !link.contains(char::is_whitespace) && !link.contains(char::is_control)).then_some(link)
}

impl App {
    pub fn new(source: Source, view: View, picture: Option<PathBuf>) -> Self {
        let mut app = App {
            source,
            is_sample: false,
            data: None,
            cities: vec![],
            problem: None,
            message: None,
            map: MapView::new(),
            clock: Clock::default(),
            last_frame: None,
            view,
            scout: Scout::default(),
            pathway: Pathway::default(),
            todos: Todos::default(),
            show_finds: true,
            spots: vec![],
            selected: None,
            city: None,
            status: None,
            project: None,
            all_next: false,
            scroll: None,
            changed: Arc::default(),
            picture: picture.map(|path| Picture {
                path,
                frames: 0,
                done: Arc::default(),
            }),
            #[cfg(debug_assertions)]
            point: None,
        };
        app.reload();
        if app.picture.is_some() {
            app.clock.pose();
        }
        app
    }

    /// Looks at the file every two seconds from its own thread, so an idle window stays idle.
    pub fn watch(&self, ctx: &egui::Context) {
        let Some(path) = self.source.path.clone() else {
            return;
        };
        let (changed, ctx) = (self.changed.clone(), ctx.clone());
        std::thread::spawn(move || {
            let stamp = || {
                std::fs::metadata(&path)
                    .ok()
                    .map(|m| (m.modified().ok(), m.len()))
            };
            // No stamp yet: a change between the first load and now still counts.
            let mut last = None;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let now = stamp();
                if last != Some(now) {
                    last = Some(now);
                    changed.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            }
        });
    }

    fn reload(&mut self) {
        let real_data = self.data.is_some() && !self.is_sample;
        let path = self
            .source
            .path
            .as_ref()
            .filter(|p| self.source.chosen || real_data || p.exists());
        let Some(path) = path else {
            if self.data.is_none() {
                self.is_sample = true;
                self.set_data(sample());
            }
            return;
        };
        match data::load(path) {
            Ok(data) => {
                self.is_sample = false;
                self.problem = None;
                self.set_data(data);
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// Swaps the data in and finds the selection and the filters again.
    fn set_data(&mut self, data: Data) {
        let old = self.data.take();
        let selected = self.selected.and_then(|i| old.as_ref()?.shots.get(i));
        self.selected = selected.and_then(|s| {
            let by_id = |n: &Shot| n.id.is_some() && n.id == s.id;
            let shots = &data.shots;
            shots
                .iter()
                .position(by_id)
                .or_else(|| shots.iter().position(|n| n.is_same(s)))
        });
        let cities = map::cities(&data);
        self.city = self.city.and_then(|i| {
            let old = self.cities.get(i)?;
            cities
                .iter()
                .position(|c| c.name == old.name && c.at.distance(old.at) < 1.0)
        });
        let known = |p: &String| {
            data.projects.iter().any(|n| same_name(&n.name, p))
                || data
                    .shots
                    .iter()
                    .any(|s| s.projects.iter().any(|n| same_name(n, p)))
        };
        self.project = self.project.take().filter(known);
        self.cities = cities;
        self.spots = map::spots(&data);
        self.data = Some(data);
    }

    fn city_of(&self, shot: usize) -> Option<usize> {
        self.cities.iter().position(|c| c.shots.contains(&shot))
    }

    fn show_all(&mut self) {
        (self.city, self.status, self.project) = (None, None, None);
    }

    fn select(&mut self, shot: usize) {
        if self.selected == Some(shot) {
            self.selected = None;
            return;
        }
        self.selected = Some(shot);
        self.scroll = Some(ScrollTo::Selected);
        if !self.listed().contains(&shot) {
            self.show_all();
        }
        if let Some(city) = self.city_of(shot) {
            self.map.center_on(self.cities[city].at);
        }
    }

    fn click_map(&mut self, click: Click) {
        self.selected = None;
        self.city = match click {
            Click::City(i) if self.city != Some(i) => Some(i),
            Click::Spot(i) => {
                let find = self.spots.get(i).and_then(|s| s.finds.first());
                if let (Some(data), Some(&find)) = (&self.data, find) {
                    self.scout.go_to(&data.finds[find].id);
                    self.view = View::Scout;
                }
                None
            }
            _ => None,
        };
        if let Some(city) = self.city {
            self.scroll = Some(ScrollTo::List);
            // A pin that the other filters leave empty is clicked to see its shots.
            let focus = self.focus();
            let shots = self.data.as_ref().map_or(&[][..], |d| &d.shots);
            if !self.cities[city]
                .shots
                .iter()
                .any(|&i| focus.passes(&shots[i]))
            {
                (self.status, self.project) = (None, None);
            }
        }
    }

    fn focus(&self) -> Focus<'_> {
        Focus {
            city: self.selected.and_then(|s| self.city_of(s)).or(self.city),
            status: self.status,
            project: self.project.as_deref(),
        }
    }

    /// The shots that pass the filters, newest first.
    fn listed(&self) -> Vec<usize> {
        let Some(data) = &self.data else {
            return vec![];
        };
        let focus = self.focus();
        let mut out: Vec<usize> = (0..data.shots.len())
            .filter(|i| self.city.is_none_or(|c| self.cities[c].shots.contains(i)))
            .filter(|&i| focus.passes(&data.shots[i]))
            .collect();
        out.sort_by_key(|&i| std::cmp::Reverse(day(&data.shots[i].sent)));
        out
    }

    fn save_status(&mut self, shot: usize, status: Status) {
        let shot = self.data.as_ref().and_then(|d| d.shots.get(shot)).cloned();
        let Some(shot) = shot.filter(|s| s.status != status) else {
            return;
        };
        if let (false, Some(path)) = (self.is_sample, &self.source.path) {
            let saved = data::set_status(path, &shot, status);
            self.saved(saved);
        } else {
            self.edit(|data| {
                let found = data.shots.iter_mut().find(|s| s.id == shot.id);
                found.ok_or("That shot is gone.")?.status = status;
                Ok(())
            });
        }
    }

    /// Changes the file, or only the screen while the sample is open.
    fn edit(&mut self, change: impl FnOnce(&mut Data) -> Result<(), String>) {
        if self.is_sample {
            let Some(mut data) = self.data.clone() else {
                return;
            };
            if change(&mut data).is_ok() {
                self.set_data(data);
                let text = "This is sample data, so the change is only on screen.";
                self.message = Some((text.into(), None));
            }
        } else if let Some(path) = &self.source.path {
            let saved = data::edit(path, change).map(|(data, ())| data);
            self.saved(saved);
        }
    }

    fn saved(&mut self, result: Result<Data, String>) {
        match result {
            Ok(data) => {
                self.problem = None;
                self.set_data(data);
            }
            Err(e) => self.message = Some((format!("The change was not saved. {e}"), None)),
        }
    }

    fn set_find(&mut self, id: &str, status: FindStatus) {
        self.edit(|data| {
            let found = data.finds.iter_mut().find(|f| f.id == id);
            found.ok_or("That find is no longer in the file.")?.status = status;
            Ok(())
        });
    }

    fn set_step(&mut self, id: String, done: bool) {
        self.edit(|data| {
            data.steps_done.retain(|s| *s != id);
            if done {
                data.steps_done.push(id);
            }
            Ok(())
        });
    }

    fn do_todo(&mut self, id: &str, done: bool) {
        let today = chrono::Local::now().date_naive().to_string();
        self.edit(|data| {
            let found = data.todos.iter_mut().find(|t| t.id == id);
            found.ok_or("That to-do is no longer in the file.")?.done = done.then_some(today);
            Ok(())
        });
    }

    fn ask(&mut self, ctx: &egui::Context, ask: Ask, shot: Option<usize>) {
        let (Some(data), Some(path)) = (&self.data, &self.source.path) else {
            return;
        };
        let shot = shot.and_then(|i| data.shots.get(i));
        self.start_claude(ctx, &claude::prompt(ask, shot, path));
    }

    fn start_dig(&mut self, ctx: &egui::Context, wish: &str, want: Option<FindKind>) {
        let (Some(data), Some(path)) = (&self.data, &self.source.path) else {
            return;
        };
        let code = data.goal.as_deref();
        let name = code.map(|c| {
            library::country(c).map_or(c.to_owned(), |c| crate::scout::in_a_sentence(&c.name))
        });
        let places = crate::scout::places(want, code);
        self.start_claude(
            ctx,
            &claude::dig_prompt(wish, want, name.as_deref(), &places, path),
        );
    }

    fn start_claude(&mut self, ctx: &egui::Context, prompt: &str) {
        let Some(data) = self.data.as_ref().filter(|_| !self.is_sample) else {
            return;
        };
        self.message = match claude::start(prompt, &claude::folder(data)) {
            Outcome::Opened => None,
            Outcome::Copy(command) => {
                ctx.copy_text(command);
                let text = "The command is copied. Paste it in a terminal to start Claude.";
                Some((text.into(), None))
            }
            Outcome::Missing => {
                let text = format!(
                    "Claude Code was not found. Install it from {}",
                    claude::INSTALL
                );
                Some((text, Some(claude::INSTALL)))
            }
            Outcome::Failed(why) => Some((why, None)),
        };
    }

    fn act(&mut self, ctx: &egui::Context, act: Act) {
        self.message = None;
        match act {
            Act::View(view) => self.view = view,
            Act::Goal(code) => {
                self.pathway.show_country(&code);
                if self
                    .data
                    .as_ref()
                    .is_some_and(|d| d.goal.as_ref() != Some(&code))
                {
                    self.edit(|data| {
                        data.goal = Some(code);
                        Ok(())
                    });
                }
            }
            Act::Step(id, done) => self.set_step(id, done),
            Act::Find(id, status) => self.set_find(&id, status),
            Act::AddTodo(text, due) => self.edit(|data| {
                data.todos.push(Todo::new(text, due));
                data::fill_ids(data);
                Ok(())
            }),
            Act::DoTodo(id, done) => self.do_todo(&id, done),
            Act::DropTodo(id) => self.edit(|data| {
                data.todos.retain(|t| t.id != id);
                Ok(())
            }),
            Act::TodoStep(id, n, text, done) => self.edit(|data| {
                let todo = data.todos.iter_mut().find(|t| t.id == id);
                // The list may have changed since it was drawn.
                let step = todo.and_then(|t| t.steps.get_mut(n));
                let step = step.filter(|s| s.text == text);
                step.ok_or("That step is no longer in the file.")?.done = done;
                Ok(())
            }),
            Act::AddStep(id, text) => self.edit(|data| {
                let todo = data.todos.iter_mut().find(|t| t.id == id);
                let todo = todo.ok_or("That to-do is no longer in the file.")?;
                todo.steps.push(TodoStep::new(text));
                Ok(())
            }),
            Act::Dig(wish, want) => self.start_dig(ctx, &wish, want),
            Act::Keep(n) => {
                if let Some(degree) = library::degrees().get(n) {
                    self.edit(|data| {
                        data.finds.push(crate::scout::to_find(degree));
                        data::fill_ids(data);
                        Ok(())
                    });
                }
            }
            Act::Write(id) => {
                let find = self.data.iter().flat_map(|d| &d.finds);
                let find = find.into_iter().find(|f| f.id == id);
                if let (Some(find), Some(path)) = (find, &self.source.path) {
                    let prompt = claude::draft_prompt(&id, &find.place, path);
                    self.start_claude(ctx, &prompt);
                }
            }
            Act::Draft(id, subject, draft) => self.edit(|data| {
                let found = data.finds.iter_mut().find(|f| f.id == id);
                let find = found.ok_or("That find is no longer in the file.")?;
                find.subject = Some(subject).filter(|t| !t.trim().is_empty());
                find.draft = Some(draft).filter(|t| !t.trim().is_empty());
                Ok(())
            }),
            Act::Sent(id) => {
                let today = chrono::Local::now().date_naive();
                self.edit(|data| data::sent(data, &id, today).map(drop));
                if self.message.is_none() {
                    let text = "It's on your map, with a follow-up date in 14 days.";
                    self.message = Some((text.into(), None));
                }
            }
            Act::Mail(link) => {
                if let Err(why) = claude::open_mail(&link) {
                    self.message = Some((why, None));
                }
            }
            Act::Copy(text) => ctx.copy_text(text),
            Act::Select(shot) => self.select(shot),
            Act::Set(shot, status) => self.save_status(shot, status),
            Act::Status(status) => {
                self.status = (self.status != Some(status)).then_some(status);
                self.selected = None;
                self.scroll = self.status.map(|_| ScrollTo::List);
            }
            Act::Project(name) => {
                let on = self.project.as_ref().is_some_and(|p| same_name(p, &name));
                self.show_all();
                self.selected = None;
                if !on {
                    self.project = Some(name);
                    self.scroll = Some(ScrollTo::List);
                }
            }
            Act::Open(link) => ctx.open_url(egui::OpenUrl::new_tab(link)),
            Act::Ask(ask, shot) => self.ask(ctx, ask, shot),
            Act::ShowAll => self.show_all(),
            Act::AllNext => self.all_next = !self.all_next,
        }
        ctx.request_repaint();
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let (time, focused, minimized) =
            ui.input(|i| (i.time, i.focused, i.viewport().minimized.unwrap_or(false)));
        // While the window opens it may not have the focus yet: give it a moment.
        let opening = time < 1.0;
        let awake = (focused || opening) && !minimized && self.picture.is_none();
        let since = time - self.last_frame.unwrap_or(time);
        let dt = if awake {
            since.clamp(0.0, 0.1) as f32
        } else {
            0.0
        };
        self.last_frame = Some(time);
        if !awake && !self.clock.intro_done(self.cities.len()) {
            self.clock.finish();
        }

        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.show_all();
            (self.selected, self.message) = (None, None);
        }

        let area = ui.max_rect();
        let mut acts = vec![];
        let bar = Rect::from_min_size(area.min, vec2(area.width(), BAR));
        self.tabs(ui, bar, &mut acts);
        let mut area = Rect::from_min_max(pos2(area.left(), bar.bottom()), area.max);
        // On the map the notes float; elsewhere they would cover something to read.
        if self.view != View::Map {
            ui.painter().rect_filled(area, 0.0, theme::PANEL);
            area.min.y = self.notes(ui, area);
        }
        match self.view {
            View::Map => self.map_view(ui, area, dt, awake, &mut acts),
            View::Scout => {
                let can_ask = self.data.is_some() && !self.is_sample;
                self.scout
                    .show(ui, area, self.data.as_ref(), can_ask, &mut acts);
            }
            View::Todo => self.todos.show(ui, area, self.data.as_ref(), &mut acts),
            View::Pathway => self.pathway.show(ui, area, self.data.as_ref(), &mut acts),
        }
        if self.view == View::Map {
            self.notes(ui, area);
        }
        for act in acts {
            self.act(ui.ctx(), act);
        }
        self.take_picture(ui);
    }

    fn tabs(&self, ui: &mut Ui, bar: Rect, acts: &mut Vec<Act>) {
        ui.painter().rect_filled(bar, 0.0, theme::SHADE);
        let mut squares = Squares::new(pixel::unit(ui, 2.0));
        let u = squares.unit;
        let line = |up: f32| {
            let min = pos2(bar.left(), bar.bottom() - up * u);
            Rect::from_min_size(min, vec2(bar.width(), u))
        };
        squares.rect(line(1.0), theme::INK);
        squares.rect(line(2.0), theme::EDGE);
        squares.paint(ui.painter());
        let inside = bar.shrink2(vec2(14.0, 8.0));
        ui.scope_builder(
            egui::UiBuilder::new().id_salt("tabs").max_rect(inside),
            |ui| {
                ui.horizontal(|ui| {
                    let todos = self.data.as_ref().map_or(&[][..], |d| &d.todos);
                    let todo = match todos.iter().filter(|t| t.done.is_none()).count() {
                        0 => "To do".to_owned(),
                        n => format!("To do ({n})"),
                    };
                    let tabs = [
                        (View::Map, "Map"),
                        (View::Todo, &todo),
                        (View::Scout, "Scout"),
                        (View::Pathway, "Pathway"),
                    ];
                    for (view, name) in tabs {
                        let on = self.view == view;
                        let look = Look {
                            pad: vec2(18.0, 6.0),
                            ..if on { WARM } else { PLAIN }
                        };
                        if pixel::button(ui, name, look, on).clicked() {
                            acts.push(Act::View(view));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                        let off = self.data.is_none() || self.is_sample;
                        ask_button(ui, &Ask::GENERAL, None, off, acts);
                    });
                });
            },
        );
    }

    fn map_view(&mut self, ui: &mut Ui, area: Rect, dt: f32, awake: bool, acts: &mut Vec<Act>) {
        let width = (area.width() * 0.3).clamp(340.0, 390.0).round();
        let side = Rect::from_min_max(pos2(area.right() - width, area.top()), area.max);
        ui.painter().rect_filled(side, 0.0, theme::PANEL);
        let mut inside = side;
        inside.min += vec2(24.0, 10.0);
        inside.max.x -= 8.0;
        let builder = egui::UiBuilder::new().id_salt("panel").max_rect(inside);
        ui.scope_builder(builder, |ui| self.panel(ui, acts));

        let rect = Rect::from_min_max(area.min, pos2(side.left(), area.bottom()));
        let scene = Scene {
            data: self.data.as_ref(),
            cities: &self.cities,
            spots: if self.show_finds { &self.spots } else { &[] },
            focus: Focus {
                city: self.selected.and_then(|s| self.city_of(s)).or(self.city),
                status: self.status,
                project: self.project.as_deref(),
            },
        };
        let (click, moving) = self.map.show(ui, rect, scene, &mut self.clock, dt, awake);
        let mut squares = Squares::new(pixel::unit(ui, 2.0));
        let u = squares.unit;
        let edge = Rect::from_min_size(side.min, vec2(u, side.height()));
        squares.rect(edge, theme::INK);
        squares.rect(edge.translate(vec2(u, 0.0)), theme::EDGE);
        squares.paint(ui.painter());
        self.map_buttons(ui, rect);
        if let Some(click) = click {
            self.click_map(click);
            ui.request_repaint();
        }
        if awake {
            ui.request_repaint_after(if moving { FRAME } else { CALM_FRAME });
        }
    }

    /// Plain sentences at the top of the map: sample data, or what is wrong.
    /// Returns where the free space below them starts.
    fn notes(&mut self, ui: &mut Ui, rect: Rect) -> f32 {
        let mut top = rect.top() + 16.0;
        let start = top;
        let mut note = |ui: &mut Ui, text: String| {
            let width = (rect.width() - 56.0).min(560.0);
            let galley = ui.painter().layout(
                text,
                egui::FontId::proportional(theme::READ),
                theme::TEXT,
                width,
            );
            let min = pos2(rect.left() + 16.0, top);
            let place = Rect::from_min_size(min, galley.size() + vec2(24.0, 14.0));
            pixel::panel(ui, place, theme::PANEL);
            ui.painter()
                .galley(place.min + vec2(12.0, 7.0), galley, theme::TEXT);
            top = place.bottom() + 8.0;
            place
        };
        if let Some(problem) = &self.problem {
            let then = if self.data.is_some() {
                " Showing the last good version."
            } else {
                ""
            };
            note(ui, format!("{problem}{then}"));
        } else if self.is_sample && self.view == View::Map {
            note(ui, "Sample data".into());
        }
        if let Some((text, link)) = self.message.clone() {
            let place = note(ui, text);
            let response = ui.interact(place, ui.scope_id().with("message"), Sense::click());
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.message = None;
                if let Some(link) = link {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(link));
                }
            }
        }
        if top == start { rect.top() } else { top - 8.0 }
    }

    fn map_buttons(&mut self, ui: &mut Ui, rect: Rect) {
        let min = pos2(rect.left() + 14.0, rect.bottom() - 48.0);
        let place = Rect::from_min_size(min, vec2(rect.width() - 28.0, 40.0));
        let builder = egui::UiBuilder::new()
            .id_salt("map buttons")
            .max_rect(place);
        ui.scope_builder(builder, |ui| {
            ui.horizontal(|ui| {
                let quiet = Look {
                    text: theme::QUIET,
                    ..PLAIN
                };
                let look = if self.map.is_fitted() { quiet } else { PLAIN };
                if pixel::button(ui, "Reset view", look, false).clicked() {
                    self.map.reset();
                    ui.request_repaint();
                }
                if !self.spots.is_empty() {
                    let name = if self.show_finds {
                        "Hide finds"
                    } else {
                        "Show finds"
                    };
                    if pixel::button(ui, name, PLAIN, false).clicked() {
                        self.show_finds = !self.show_finds;
                        ui.request_repaint();
                    }
                }
            });
        });
    }

    fn panel(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let Some(data) = &self.data else {
            ui.label(RichText::new("Nothing to show yet").font(theme::pixel(theme::TITLE)));
            ui.add_space(6.0);
            quiet(ui, "The map fills in as soon as the file can be read.");
            return;
        };
        headline(ui, data, self.cities.len());
        ui.add_space(6.0);
        filters(ui, data, self.status, acts);
        ui.add_space(8.0);

        let scroll = self.scroll.take();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.sections(ui, data, scroll, acts);
                ui.add_space(16.0);
            });
    }

    /// Next up, projects and the list, in one scrolling column.
    fn sections(&self, ui: &mut Ui, data: &Data, scroll: Option<ScrollTo>, acts: &mut Vec<Act>) {
        let today = chrono::Local::now().date_naive();
        let next = next_up(&data.shots);
        if !next.is_empty() {
            section(ui, "Next up", None);
            let rows = if self.all_next { next.len() } else { NEXT_ROWS };
            for &(i, date) in next.iter().take(rows) {
                let shot = &data.shots[i];
                let when = date.map(|d| due(d, today));
                let (right, below) = if shot.status == Status::Todo {
                    ((Status::Todo.label().to_owned(), theme::PINK), when)
                } else {
                    (when.unwrap_or_default(), None)
                };
                let row = Row {
                    dot: Some(theme::status_color(shot.status)),
                    title: &shot.place,
                    detail: &shot.what,
                    right,
                    below,
                };
                if row
                    .show(ui, ("next", i), self.selected == Some(i))
                    .0
                    .clicked()
                {
                    acts.push(Act::Select(i));
                }
            }
            if next.len() > NEXT_ROWS {
                let text = if self.all_next {
                    "Show fewer".to_owned()
                } else {
                    format!("Show {} more", next.len() - NEXT_ROWS)
                };
                ui.horizontal(|ui| {
                    ui.add_space(17.0);
                    if text_button(ui, &text).clicked() {
                        acts.push(Act::AllNext);
                    }
                });
            }
        }

        if !data.projects.is_empty() {
            section(ui, "Projects", None);
            for (n, project) in data.projects.iter().enumerate() {
                let mentions = |s: &&Shot| s.projects.iter().any(|p| same_name(p, &project.name));
                let right = match data.shots.iter().filter(mentions).count() {
                    0 => "Not used yet".to_owned(),
                    n => plural(n, "shot", "shots"),
                };
                let link = web_link(project.link.as_deref());
                let row = Row {
                    dot: None,
                    title: &project.name,
                    detail: &project.about,
                    right: (right, theme::QUIET),
                    below: link.map(|_| ("Open link".into(), theme::SKY)),
                };
                let on = self
                    .project
                    .as_ref()
                    .is_some_and(|p| same_name(p, &project.name));
                let (response, below) = row.show(ui, ("project", n), on);
                let opened = link.is_some_and(|link| {
                    let id = ui.scope_id().with(("link", n));
                    let response = ui.interact(below.expand(4.0), id, Sense::click());
                    if response.hovered() || response.has_focus() {
                        let line = Stroke::new(1.0, theme::SKY);
                        ui.painter().hline(below.x_range(), below.bottom(), line);
                    }
                    let response = response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(link);
                    if response.clicked() {
                        acts.push(Act::Open(link.to_owned()));
                    }
                    response.clicked()
                });
                if response.clicked() && !opened {
                    acts.push(Act::Project(project.name.clone()));
                }
            }
        }

        let mut title = match (self.status, &self.project) {
            (Some(s), Some(p)) => format!("{}, {p}", s.label()),
            (Some(s), None) => s.label().to_owned(),
            (None, Some(p)) => p.clone(),
            (None, None) => "All shots".to_owned(),
        };
        let filtered = self.city.is_some() || self.status.is_some() || self.project.is_some();
        if let Some(city) = self.city {
            let name = &self.cities[city].name;
            title = if title == "All shots" {
                format!("Sent to {name}")
            } else {
                format!("{title}, {name}")
            };
        }
        let (header, clear) = section(ui, &title, filtered.then_some("Show all"));
        if clear {
            acts.push(Act::ShowAll);
        }
        if scroll == Some(ScrollTo::List) {
            ui.scroll_to_rect(header, Some(Align::TOP));
        }

        let listed = self.listed();
        if data.shots.is_empty() {
            quiet(
                ui,
                "No shots yet. Add the first one to the file and it lands on the map:",
            );
            if let Some(path) = &self.source.path {
                quiet(ui, &path.display().to_string());
            }
        } else if listed.is_empty() {
            quiet(ui, "Nothing here right now.");
        }
        for i in listed {
            let shot = &data.shots[i];
            let open = self.selected == Some(i);
            let city = if self.city_of(i).is_some() {
                shot.city.as_str()
            } else {
                "Remote"
            };
            let detail = match shot.what.as_str() {
                "" => city.to_owned(),
                what => format!("{city}, {what}"),
            };
            let row = Row {
                dot: Some(theme::status_color(shot.status)),
                title: &shot.place,
                detail: &detail,
                right: (show_text_day(&shot.sent, today), theme::QUIET),
                below: Some((shot.status.label().into(), theme::status_color(shot.status))),
            };
            let (response, _) = row.show(ui, ("list", i), open);
            if response.clicked() {
                acts.push(Act::Select(i));
            }
            if open {
                details(ui, i, shot, today, self.is_sample, acts);
                if scroll == Some(ScrollTo::Selected) {
                    let bottom = ui.min_rect().bottom();
                    let whole =
                        Rect::from_min_max(response.rect.min, pos2(response.rect.right(), bottom));
                    ui.scroll_to_rect(whole, None);
                }
            }
        }
    }

    fn take_picture(&mut self, ui: &Ui) {
        let Some(picture) = &mut self.picture else {
            return;
        };
        if picture.done.load(Ordering::Relaxed) {
            ui.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        picture.frames += 1;
        ui.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        // The first frames settle the layout and any scrolling.
        if picture.frames == 40 {
            let (path, done, ctx) = (picture.path.clone(), picture.done.clone(), ui.ctx().clone());
            ui.ctx().request_screenshot(move |shot| {
                let [w, h] = shot.resolution().map(|n| n as u32);
                let format = image::ExtendedColorType::Rgba8;
                match image::save_buffer(&path, shot.as_raw(), w, h, format) {
                    Ok(()) => println!("Saved {}", path.display()),
                    Err(e) => {
                        eprintln!("Could not save {}: {e}", path.display());
                        std::process::exit(1);
                    }
                }
                done.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
        ui.request_repaint();
    }

    /// Opens in a given state, to check its look with `--screenshot`.
    #[cfg(debug_assertions)]
    pub fn stage(&mut self, ctx: &egui::Context, stage: Stage) {
        if let Some(row) = stage.row {
            self.select(row);
        }
        if let Some(name) = stage.project {
            self.act(ctx, Act::Project(name));
        }
        if let Some(city) = stage.city {
            self.click_map(Click::City(city));
        }
        if let Some(zoom) = stage.zoom {
            let at = self
                .selected
                .and_then(|s| self.city_of(s))
                .or(self.city)
                .unwrap_or(0);
            self.map.zoom_to(self.cities[at].at, zoom);
        }
        if let Some(tab) = &stage.tab {
            self.scout.show_tab(tab);
            let mut finds = self.data.iter().flat_map(|d| &d.finds);
            if let Some(find) = finds.find(|f| tab == "email" && f.draft.is_some()) {
                self.scout.read(find);
            }
        }
        if stage.places {
            self.scout.show_tab("places");
            self.todos.open_done();
        }
        self.point = stage.point.map(Pos2::from);
        if stage.ask {
            self.ask(ctx, Ask::FollowUp, stage.row);
        }
    }
}

#[cfg(debug_assertions)]
#[derive(Default)]
pub struct Stage {
    pub tab: Option<String>,
    pub row: Option<usize>,
    pub city: Option<usize>,
    pub zoom: Option<f32>,
    pub project: Option<String>,
    pub places: bool,
    /// Where the pointer is, and clicks once.
    pub point: Option<[f32; 2]>,
    pub ask: bool,
}

pub fn quiet(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(theme::read(text).color(theme::QUIET)).wrap());
}

pub fn text_button(ui: &mut Ui, text: &str) -> Response {
    let text = RichText::new(text)
        .font(theme::pixel(theme::BODY))
        .color(theme::SKY);
    ui.add(egui::Link::new(text))
}

fn headline(ui: &mut Ui, data: &Data, cities: usize) {
    let total = data.shots.len();
    let remote = data
        .shots
        .iter()
        .filter(|s| s.lat.is_none() || s.lon.is_none())
        .count();
    let places = match (cities, remote) {
        (0, 0) => String::new(),
        (0, _) => format!("{remote} remote"),
        (_, 0) => format!("to {}", plural(cities, "city", "cities")),
        _ => format!("to {}, {remote} remote", plural(cities, "city", "cities")),
    };
    let number = RichText::new(total.to_string()).font(theme::pixel(theme::HUGE));
    let number = ui.label(number).rect;
    let at = pos2(number.right() + 14.0, number.center().y);
    let sent = if total == 1 {
        "shot sent"
    } else {
        "shots sent"
    };
    let (above, below) = (egui::Align2::LEFT_BOTTOM, egui::Align2::LEFT_TOP);
    ui.painter()
        .text(at, above, sent, theme::pixel(theme::TITLE), theme::TEXT);
    ui.painter().text(
        at + vec2(0.0, 2.0),
        below,
        places,
        theme::pixel(theme::BODY),
        theme::QUIET,
    );
}

/// Counts by status, in two columns. A click filters the list and the map.
fn filters(ui: &mut Ui, data: &Data, chosen: Option<Status>, acts: &mut Vec<Act>) {
    let width = (ui.available_width() - GUTTER) / 2.0;
    let (area, _) = ui.allocate_exact_size(vec2(width * 2.0, 88.0), Sense::hover());
    for (n, status) in FILTERS.into_iter().enumerate() {
        let count = data.shots.iter().filter(|s| s.status == status).count();
        let (column, row) = ((n % 2) as f32, (n / 2) as f32);
        let min = area.min + vec2(column * (width + 8.0) - 8.0, row * 30.0);
        let place = Rect::from_min_size(min, vec2(width + 8.0, 28.0));
        let on = chosen == Some(status);
        let response = ui
            .interact(place, ui.scope_id().with(("filter", n)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            let text = format!("{}, {count}", status.label());
            egui::WidgetInfo::selected(egui::Role::Button, true, on, text)
        });
        backdrop(ui, place, on, &response);
        let color = if count == 0 {
            theme::QUIET
        } else {
            theme::TEXT
        };
        let label = theme::line(ui, status.label(), theme::BODY, color, width - 56.0);
        let number = theme::line(ui, &count.to_string(), theme::BODY, color, 40.0);
        let y = place.center().y;
        let faded = if count == 0 { 0.45 } else { 1.0 };
        let dot = theme::status_color(status).gamma_multiply(faded);
        mark(ui, pos2(place.left() + 12.0, y), dot);
        let top = y - label.size().y / 2.0;
        let right = place.right() - if column == 0.0 { 20.0 } else { 8.0 } - number.size().x;
        ui.painter()
            .galley(pos2(place.left() + 25.0, top), label, color);
        ui.painter().galley(pos2(right, top), number, color);
        if response.clicked() {
            acts.push(Act::Status(status));
        }
    }
}

/// A rule and a title, with an optional button at the right. Returns whether it was clicked.
fn section(ui: &mut Ui, title: &str, button: Option<&str>) -> (Rect, bool) {
    ui.add_space(8.0);
    let width = ui.available_width() - GUTTER;
    let (rule, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    pixel::rule(ui, rule.min, width);
    ui.add_space(6.0);
    let room = if button.is_some() { 80.0 } else { 0.0 };
    let galley = theme::line(ui, title, theme::BODY, theme::QUIET, width - room);
    let title = ui.label(galley).rect;
    ui.add_space(2.0);
    let clicked = button.is_some_and(|text| {
        let galley = theme::line(ui, text, theme::BODY, Color32::PLACEHOLDER, 100.0);
        let size = galley.size();
        let min = pos2(rule.right() - size.x, title.center().y - size.y / 2.0);
        let place = Rect::from_min_size(min, size);
        let response = ui.interact(
            place.expand(6.0),
            ui.scope_id().with("clear"),
            Sense::click(),
        );
        let lit = response.hovered() || response.has_focus();
        ui.painter()
            .galley(min, galley, if lit { theme::TEXT } else { theme::SKY });
        response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    });
    (rule.union(title), clicked)
}

/// A small gem in the colour of a status.
fn mark(ui: &Ui, center: Pos2, color: Color32) {
    let u = pixel::unit(ui, 2.0);
    let mut squares = Squares::new(u);
    let from = pixel::snap(ui, center - vec2(2.5, 2.5) * u);
    squares.block(from, 1, 0, 3, 5, color);
    squares.block(from, 0, 1, 5, 3, color);
    squares.block(from, 1, 1, 1, 1, color.lerp_to_gamma(theme::TEXT, 0.6));
    squares.paint(ui.painter());
}

fn backdrop(ui: &Ui, place: Rect, on: bool, response: &Response) {
    if on {
        pixel::panel(ui, place, theme::RAISED);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(place, 0.0, theme::RAISED.gamma_multiply(0.5));
    }
    if response.has_focus() {
        let line = Stroke::new(2.0, theme::SKY);
        ui.painter()
            .rect_stroke(place, 0.0, line, egui::StrokeKind::Inside);
    }
}

/// Two lines: a title with something on the right, and a quieter line below.
struct Row<'a> {
    dot: Option<Color32>,
    title: &'a str,
    detail: &'a str,
    right: (String, Color32),
    below: Option<(String, Color32)>,
}

impl Row<'_> {
    /// Returns the row and the place of the text at the lower right.
    fn show(
        &self,
        ui: &mut Ui,
        id: impl std::hash::Hash + std::fmt::Debug,
        on: bool,
    ) -> (Response, Rect) {
        let size = vec2(ui.available_width() - GUTTER, 47.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let place = rect.expand2(vec2(8.0, 0.0));
        let response = ui
            .interact(place, ui.scope_id().with(id), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            let text = format!("{}, {}, {}", self.title, self.detail, self.right.0);
            egui::WidgetInfo::selected(egui::Role::Button, true, on, text)
        });
        backdrop(ui, place, on, &response);
        let left = rect.left() + if self.dot.is_some() { 17.0 } else { 0.0 };
        let y = |line: f32| rect.top() + 14.0 + line * 19.0;
        let right = |text: &(String, Color32), y: f32| {
            let galley = theme::clean(ui, &text.0, text.1, 170.0);
            let min = pos2(rect.right() - galley.size().x, y - galley.size().y / 2.0);
            let spot = Rect::from_min_size(min, galley.size());
            pixel::text(ui, min, galley, text.1);
            spot
        };
        let first = right(&self.right, y(0.0));
        let below = self.below.as_ref().map(|text| right(text, y(1.0)));
        let room = first.left() - 10.0 - left;
        let title = theme::line(ui, self.title, theme::BODY, theme::TEXT, room);
        pixel::text(
            ui,
            pos2(left, y(0.0) - title.size().y / 2.0),
            title,
            theme::TEXT,
        );
        let end = below.map_or(rect.right(), |b| b.left() - 10.0);
        let detail = theme::clean(ui, self.detail, theme::QUIET, end - left);
        pixel::text(
            ui,
            pos2(left, y(1.0) - detail.size().y / 2.0),
            detail,
            theme::QUIET,
        );
        let below = below.unwrap_or(Rect::NOTHING);
        if let Some(dot) = self.dot {
            mark(ui, pos2(rect.left() + 5.0, rect.top() + 14.0), dot);
        }
        (response, below)
    }
}

/// The open part of a row.
fn details(
    ui: &mut Ui,
    index: usize,
    shot: &Shot,
    today: NaiveDate,
    sample: bool,
    acts: &mut Vec<Act>,
) {
    let name = |ui: &mut Ui, name: &str| {
        let label = theme::clean(ui, name, theme::QUIET, 72.0);
        let (at, _) = ui.allocate_exact_size(vec2(74.0, label.size().y), Sense::hover());
        ui.painter().galley(at.min, label, theme::QUIET);
    };
    let fact = |ui: &mut Ui, label: &str, text: &str, color| {
        if !text.trim().is_empty() {
            ui.horizontal_top(|ui| {
                name(ui, label);
                let text = theme::read(text).color(color);
                ui.add(egui::Label::new(text).wrap().selectable(true));
            });
        }
    };
    let margin = Margin {
        left: 17,
        right: 12,
        top: 6,
        bottom: 12,
    };
    egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        fact(ui, "To", &shot.to, theme::TEXT);
        fact(ui, "Sent", &show_text_day(&shot.sent, today), theme::TEXT);
        if let Some(text) = &shot.follow_up {
            let closed = matches!(shot.status, Status::Yes | Status::No);
            let (text, late) = match day(text) {
                Some(date) if !closed => (due(date, today).0, date < today),
                _ => (show_text_day(text, today), false),
            };
            fact(
                ui,
                "Follow up",
                &text,
                if late { theme::PINK } else { theme::TEXT },
            );
        }
        fact(ui, "Note", shot.note.as_deref().unwrap_or(""), theme::TEXT);
        if !shot.projects.is_empty() {
            ui.horizontal_top(|ui| {
                name(ui, "Projects");
                ui.vertical(|ui| {
                    for project in &shot.projects {
                        if text_button(ui, project).clicked() {
                            acts.push(Act::Project(project.clone()));
                        }
                    }
                });
            });
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for status in FILTERS {
                let on = shot.status == status;
                let look = if on {
                    Look {
                        fill: theme::status_color(status),
                        text: theme::INK,
                        ..PLAIN
                    }
                } else {
                    PLAIN
                };
                if pixel::button(ui, status.label(), look, on).clicked() {
                    acts.push(Act::Set(index, status));
                }
            }
        });
        ui.add_space(6.0);
        ask_button(ui, &Ask::SHOT, Some(index), sample, acts);
    });
}

/// "Ask Claude", with a short menu of what to ask.
fn ask_button(ui: &mut Ui, asks: &[Ask], shot: Option<usize>, off: bool, acts: &mut Vec<Act>) {
    ui.add_enabled_ui(!off, |ui| {
        let text = if shot.is_some() {
            "Ask Claude about this"
        } else {
            "Ask Claude"
        };
        let look = Look {
            text: theme::SKY,
            ..PLAIN
        };
        let response = pixel::button(ui, text, look, false)
            .on_disabled_hover_text("Works with your own shots file, not with the sample.");
        egui::Popup::menu(&response).show(|ui| {
            for &ask in asks {
                if ui.button(ask.label()).clicked() {
                    acts.push(Act::Ask(ask, shot));
                    ui.close();
                }
            }
        });
    });
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.changed.swap(false, Ordering::Relaxed) {
            self.reload();
        }
    }

    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        let (Some(pos), Some(picture)) = (self.point, &self.picture) else {
            return;
        };
        input
            .events
            .retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone));
        input.events.push(egui::Event::PointerMoved(pos));
        if let 5 | 6 = picture.frames {
            input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: picture.frames == 5,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    fn shot(status: &str, follow_up: Option<&str>) -> Shot {
        let value = serde_json::json!({
            "place": "P", "city": "C", "status": status, "follow_up": follow_up,
        });
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn next_up_order() {
        let shots = [
            shot("sent", Some("2026-03-01")),
            shot("yes", Some("2026-01-01")),
            shot("sent", None),
            shot("auto", Some("2026-02-01")),
            shot("todo", None),
            shot("no", Some("2026-01-01")),
            shot("sent", Some("soon")),
        ];
        let order: Vec<usize> = next_up(&shots).into_iter().map(|(i, _)| i).collect();
        assert_eq!(order, [4, 3, 0]);
    }

    #[test]
    fn overdue_starts_tomorrow() {
        let today = day("2026-03-10").unwrap();
        assert_eq!(due(day("2026-03-09").unwrap(), today).0, "Overdue, 9 Mar");
        assert_eq!(due(today, today).0, "Today");
        assert_eq!(due(day("2027-03-10").unwrap(), today).0, "10 Mar 2027");
    }

    #[test]
    fn only_web_links_open() {
        assert!(web_link(Some("https://example.com")).is_some());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "/bin/sh",
            "https://a b",
            "",
        ] {
            assert!(web_link(Some(bad)).is_none());
        }
    }

    struct Window {
        ctx: egui::Context,
        app: App,
        time: f64,
    }

    impl Window {
        fn new(path: Option<PathBuf>) -> Self {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let chosen = path.is_some();
            let app = App::new(Source { path, chosen }, View::Map, None);
            let mut window = Window {
                ctx,
                app,
                time: 0.0,
            };
            for _ in 0..120 {
                window.frame(true, vec![]);
            }
            window
        }

        /// One frame. Returns how long the app wants to wait for the next one.
        fn frame(&mut self, focused: bool, events: Vec<Event>) -> Duration {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                time: Some(self.time),
                focused,
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
            out.textures_delta.clear();
            out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        }

        fn click(&mut self, pos: Pos2) {
            self.frame(true, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
                self.frame(
                    true,
                    vec![Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers,
                    }],
                );
            }
            self.frame(true, vec![]);
        }

        fn pin(&self, name: &str) -> (usize, Pos2) {
            let i = self.app.cities.iter().position(|c| c.name == name).unwrap();
            (i, self.app.map.on_screen(self.app.cities[i].at))
        }
    }

    #[test]
    fn a_pin_filters_and_empty_map_clears() {
        let mut window = Window::new(None);
        let (toronto, at) = window.pin("Toronto");
        window.click(at);
        assert_eq!(window.app.city, Some(toronto));
        assert_eq!(window.app.listed().len(), 1);
        window.click(at);
        assert_eq!(window.app.city, None);
        window.click(at);
        window.click(pos2(450.0, 760.0));
        assert_eq!(window.app.city, None);
    }

    #[test]
    fn a_project_filters_and_a_row_centres_its_pin() {
        let mut window = Window::new(None);
        let ctx = window.ctx.clone();
        window.app.act(&ctx, Act::Project("bus buddy".into()));
        assert_eq!(window.app.listed().len(), 2);
        window.app.act(&ctx, Act::Project("Bus Buddy".into()));
        assert_eq!(window.app.listed().len(), 5);
        let berlin = window.pin("Berlin").0;
        let row = window.app.cities[berlin].shots[0];
        window.app.act(&ctx, Act::Select(row));
        for _ in 0..80 {
            window.frame(true, vec![]);
        }
        assert!(window.pin("Berlin").1.distance(pos2(448.0, 426.0)) < 2.0);
    }

    #[test]
    fn steps_finds_and_goal_are_saved() {
        let path = std::env::temp_dir().join(format!("shot-map-act-{}.json", std::process::id()));
        std::fs::write(&path, include_str!("../assets/sample.json")).unwrap();
        let mut window = Window::new(Some(path.clone()));
        let ctx = window.ctx.clone();
        let step = library::pathways().countries[0].routes[0].steps[3]
            .id
            .clone();
        let find = window.app.data.as_ref().unwrap().finds[1].id.clone();
        for act in [
            Act::Step(step.clone(), true),
            Act::Find(find.clone(), FindStatus::Saved),
            Act::Goal("CA".into()),
        ] {
            window.app.act(&ctx, act);
        }
        let saved = data::load(&path).ok().unwrap();
        assert!(saved.steps_done.contains(&step) && saved.goal.as_deref() == Some("CA"));
        assert!(
            saved
                .finds
                .iter()
                .any(|f| f.id == find && f.status == FindStatus::Saved)
        );
        window.app.act(&ctx, Act::Step(step.clone(), false));
        assert!(!data::load(&path).ok().unwrap().steps_done.contains(&step));
        for view in [View::Scout, View::Pathway] {
            window.app.act(&ctx, Act::View(view));
            for _ in 0..40 {
                window.frame(true, vec![]);
            }
            // Nothing moves in these views, so nothing repaints.
            assert!(window.frame(true, vec![]) > Duration::from_secs(1));
        }
        let _ = std::fs::remove_file(path.with_extension("json.lock"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_hollow_pin_opens_its_find() {
        let mut window = Window::new(None);
        let spot = window
            .app
            .spots
            .iter()
            .position(|s| s.name == "Boston")
            .unwrap();
        window.click(window.app.map.on_screen(window.app.spots[spot].at));
        assert!(window.app.view == View::Scout);
    }

    #[test]
    fn scrolling_zooms_around_the_pointer() {
        let mut window = Window::new(None);
        let (_, at) = window.pin("Zurich");
        let gap = window.pin("Berlin").1.distance(at);
        window.frame(true, vec![Event::PointerMoved(at)]);
        window.frame(true, vec![Event::Zoom(1.5)]);
        window.frame(true, vec![]);
        assert!(window.pin("Zurich").1.distance(at) < 0.5);
        assert!((window.pin("Berlin").1.distance(at) / gap - 1.5).abs() < 0.01);
    }

    #[test]
    fn it_rests_when_the_window_is_not_in_use() {
        let mut window = Window::new(None);
        let wait = window.frame(true, vec![]);
        assert!(
            wait > Duration::from_millis(10) && wait < Duration::from_millis(100),
            "{wait:?}"
        );
        window.frame(false, vec![]);
        window.frame(false, vec![]);
        assert!(window.frame(false, vec![]) > Duration::from_secs(60));
    }

    #[test]
    fn files_that_break_and_come_back() {
        let path = std::env::temp_dir().join(format!("shot-map-app-{}.json", std::process::id()));
        let lock = path.with_extension("json.lock");
        let _ = std::fs::remove_file(&path);
        let mut window = Window::new(Some(path.clone()));
        assert!(window.app.data.is_none() && window.app.problem.is_some());

        std::fs::write(&path, include_str!("../assets/sample.json")).unwrap();
        window.app.reload();
        window.frame(true, vec![]);
        assert!(window.app.problem.is_none() && !window.app.is_sample);

        window.app.select(1);
        window.app.save_status(1, Status::Yes);
        assert!(data::load(&path).ok().unwrap().shots[1].status == Status::Yes);
        assert_eq!(window.app.selected, Some(1));

        std::fs::write(&path, "{ oops").unwrap();
        window.app.reload();
        window.app.save_status(1, Status::No);
        window.frame(true, vec![]);
        assert!(window.app.problem.is_some() && window.app.message.is_some());
        assert_eq!(window.app.data.as_ref().unwrap().shots.len(), 5);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ oops");

        let empty = r#"{"home":{"city":"A","lat":1,"lon":1},"shots":[]}"#;
        std::fs::write(&path, empty).unwrap();
        window.app.reload();
        window.frame(true, vec![]);
        assert!(window.app.selected.is_none() && window.app.cities.is_empty());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&lock);
    }
}
