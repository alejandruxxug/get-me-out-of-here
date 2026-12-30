//! The Scout view: what was found, where to look, and the button that sends Claude looking.

use crate::{
    app::{Act, View, day, plural, quiet, show_checked, show_day, text_button, web_link},
    pixel::{self, Look, PLAIN, WARM},
    theme,
};
use chrono::NaiveDate;
use eframe::egui::{
    self, Align, Color32, Layout, Margin, Rect, RichText, ScrollArea, Sense, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};
use shot_map::{
    data::{self, Data, Find, FindKind, FindStatus},
    library::{self, Degree, Source},
};

#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    #[default]
    Finds,
    Degrees,
    Places,
}

/// The email the person is reading, while its panel is open.
struct Letter {
    id: String,
    subject: String,
    text: String,
}

#[derive(Default)]
pub struct Scout {
    tab: Tab,
    wish: String,
    letter: Option<Letter>,
    level: Option<FindKind>,
    state: Option<String>,
    want: Option<FindKind>,
    kind: Option<FindKind>,
    country: Option<String>,
    status: Option<FindStatus>,
    place_kind: Option<String>,
    place_country: Option<String>,
    /// A find to bring into view, by id.
    go_to: Option<String>,
}

const KINDS: [(Option<FindKind>, &str); 9] = [
    (None, "All"),
    (Some(FindKind::Job), "Jobs"),
    (Some(FindKind::Internship), "Internships"),
    (Some(FindKind::Scholarship), "Scholarships"),
    (Some(FindKind::Program), "Programs"),
    (Some(FindKind::Bachelors), "Bachelor's"),
    (Some(FindKind::Masters), "Master's"),
    (Some(FindKind::Phd), "PhD"),
    (Some(FindKind::Transfer), "Transfer"),
];

fn kind_name(kind: FindKind) -> &'static str {
    match kind {
        FindKind::Job => "Job",
        FindKind::Internship => "Internship",
        FindKind::Scholarship => "Scholarship",
        FindKind::Program => "Program",
        FindKind::Bachelors => "Bachelor's",
        FindKind::Masters => "Master's",
        FindKind::Phd => "PhD",
        FindKind::Transfer => "Transfer",
    }
}

fn status_name(status: FindStatus) -> &'static str {
    match status {
        FindStatus::New => "New",
        FindStatus::Saved => "Saved",
        FindStatus::Skipped => "Skipped",
        FindStatus::Applied => "Applied",
    }
}

fn country_name(code: &str) -> String {
    match code.trim() {
        "" => String::new(),
        code if code.eq_ignore_ascii_case("any") => "Anywhere".into(),
        code => library::country(code).map_or_else(|| code.to_uppercase(), |c| c.name.clone()),
    }
}

/// "the United States", but "Canada".
pub fn in_a_sentence(country: &str) -> String {
    let the = country.starts_with("United ") || country == "Netherlands";
    if the {
        format!("the {country}")
    } else {
        country.to_owned()
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// The kind of a source is free text: "internship board" and "Internships" both count.
fn fits_kind(source: &Source, kind: FindKind) -> bool {
    let text = source.kind.to_lowercase();
    // Degrees are listed under programs and scholarships.
    let degree = FindKind::ALL[4..].contains(&kind);
    if degree && (text.contains("program") || text.contains("scholarship")) {
        return true;
    }
    text.contains(&kind_name(kind).to_lowercase()) || text == "all" || text == "any"
}

/// The places worth telling Claude about: the wanted kind, in the goal country or anywhere.
pub fn places(want: Option<FindKind>, goal: Option<&str>) -> Vec<&'static Source> {
    let near = |s: &&Source| {
        s.country.is_empty() || same(&s.country, "any") || goal.is_none_or(|g| same(&s.country, g))
    };
    let kind = |s: &&Source| want.is_none_or(|k| fits_kind(s, k));
    library::sources()
        .iter()
        .filter(near)
        .filter(kind)
        .take(25)
        .collect()
}

/// Open finds first by deadline, then by fit; what is closed or skipped sinks.
fn order(finds: &mut [&Find], today: NaiveDate) {
    finds.sort_by_key(|f| {
        let closes = f.deadline.as_deref().and_then(day);
        let closed = closes.is_some_and(|d| d < today);
        let fit = std::cmp::Reverse(f.fit.unwrap_or(0));
        (
            f.status == FindStatus::Skipped,
            closed,
            closes.unwrap_or(NaiveDate::MAX),
            fit,
        )
    });
}

/// The deadline in words, and whether it is close.
fn closing(text: &str, today: NaiveDate) -> (String, bool) {
    let Some(date) = day(text) else {
        return (format!("Deadline: {text}"), false);
    };
    let shown = show_day(date, today);
    match (date - today).num_days() {
        ..=-1 => (format!("Closed {shown}"), false),
        0 => ("Closes today".into(), true),
        1 => ("Closes tomorrow".into(), true),
        n => (format!("{n} days left, {shown}"), n <= 7),
    }
}

/// When the finds were checked, without promising more than that.
fn last_checked(finds: &[Find]) -> String {
    let mut days: Vec<NaiveDate> = finds.iter().filter_map(|f| day(&f.checked)).collect();
    days.sort();
    let full = |d: &NaiveDate| show_checked(&d.to_string());
    match (days.first(), days.last()) {
        (Some(old), Some(new)) if old == new => format!("Last checked on {}.", full(new)),
        (Some(old), Some(new)) => format!(
            "Last checked on {}. The oldest check is from {}.",
            full(new),
            full(old)
        ),
        _ if finds.is_empty() => "Nobody has scouted yet.".into(),
        _ => "The finds don't say when they were checked.".into(),
    }
}

impl Scout {
    pub fn go_to(&mut self, id: &str) {
        *self = Scout {
            go_to: Some(id.to_owned()),
            want: self.want,
            wish: std::mem::take(&mut self.wish),
            ..Default::default()
        };
    }

    #[cfg(debug_assertions)]
    pub fn show_tab(&mut self, name: &str) {
        self.tab = match name {
            "places" => Tab::Places,
            "degrees" => Tab::Degrees,
            _ => Tab::Finds,
        };
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        data: Option<&Data>,
        can_ask: bool,
        acts: &mut Vec<Act>,
    ) {
        let today = chrono::Local::now().date_naive();
        ui.painter().rect_filled(area, 0.0, theme::PANEL);
        let width = (area.width() * 0.27).clamp(270.0, 330.0).round();
        let side = Rect::from_min_size(area.min, vec2(width, area.height())).shrink(16.0);
        pixel::panel(ui, side, theme::SHADE);
        let mut inside = side.shrink2(vec2(16.0, 14.0));
        // The scroll bar goes in the margin.
        inside.max.x += 11.0;
        ui.scope_builder(UiBuilder::new().id_salt("send").max_rect(inside), |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 11.0);
                self.send(ui, data, can_ask, acts);
            });
        });

        let min = pos2(area.left() + width + 4.0, area.top() + 16.0);
        let main = Rect::from_min_max(min, area.max - vec2(8.0, 0.0));
        ui.scope_builder(UiBuilder::new().id_salt("found").max_rect(main), |ui| {
            let finds = data.map_or(&[][..], |d| &d.finds);
            let tabs = [
                (Tab::Finds, plural(finds.len(), "find", "finds")),
                (Tab::Degrees, "Degrees".to_owned()),
                (Tab::Places, "Places to look".to_owned()),
            ];
            if let Some(tab) = pixel::choice(ui, self.tab, &tabs) {
                self.tab = tab;
            }
            ui.add_space(6.0);
            match self.tab {
                Tab::Finds => self.finds(ui, finds, today, can_ask, acts),
                Tab::Degrees => self.degrees(ui, finds, acts),
                Tab::Places => self.sources(ui, acts),
            }
        });
    }

    /// The left column: what to scout for, the button and the honest small print.
    fn send(&mut self, ui: &mut Ui, data: Option<&Data>, can_ask: bool, acts: &mut Vec<Act>) {
        ui.label(RichText::new("What do you want?").font(theme::pixel(theme::TITLE)));
        let goal = data.and_then(|d| d.goal.as_deref());
        let place = goal.map_or("abroad".into(), |g| {
            format!("in {}", in_a_sentence(&country_name(g)))
        });
        let text = format!(
            "Claude opens in your terminal and digs {place}, round after round, until there's an \
             email or an application you can send. You send it, never Claude."
        );
        wrapped(ui, &text, theme::TEXT);
        if goal.is_none() && text_button(ui, "Pick a goal country").clicked() {
            acts.push(Act::View(View::Pathway));
        }
        ui.add_space(8.0);
        let hint = "A paid robotics internship. Or a master's I can afford near the sea.";
        let wish = TextEdit::multiline(&mut self.wish)
            .hint_text(RichText::new(hint).color(theme::QUIET))
            .background_color(theme::RAISED)
            .margin(Margin::symmetric(10, 8))
            .char_limit(300)
            .desired_rows(3)
            .desired_width(ui.available_width() - 8.0);
        ui.add(wish);
        ui.add_space(8.0);
        let options: Vec<_> = KINDS
            .iter()
            .map(|(k, name)| (*k, (*name).to_owned()))
            .collect();
        if let Some(want) = pixel::choice(ui, self.want, &options) {
            self.want = want;
        }
        ui.add_space(8.0);
        ui.add_enabled_ui(can_ask, |ui| {
            let look = Look {
                size: theme::BIG,
                ..WARM
            };
            let size = vec2(ui.available_width() - 8.0, 62.0);
            let (id, place) = ui.allocate_space(size);
            let response = pixel::button_at(ui, place, id, "DIG", look, false);
            if response.clicked() {
                acts.push(Act::Dig(self.wish.trim().to_owned(), self.want));
            }
        });
        if !can_ask {
            quiet(
                ui,
                "The button works with your own shots file, not with the sample.",
            );
        }
        ui.add_space(8.0);
        let finds = data.map_or(&[][..], |d| &d.finds);
        wrapped(ui, &last_checked(finds), theme::TEXT);
        let text = "This is never everything that's out there, and postings change. Check the \
                    official page before you count on one.";
        quiet(ui, text);
    }

    fn finds(
        &mut self,
        ui: &mut Ui,
        finds: &[Find],
        today: NaiveDate,
        can_ask: bool,
        acts: &mut Vec<Act>,
    ) {
        if finds.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new("No finds yet").font(theme::pixel(theme::TITLE)));
            let text = "Say what you want and dig, or pick one from \u{201c}Degrees\u{201d}.";
            wrapped(ui, text, theme::QUIET);
            return;
        }
        let kinds: Vec<_> = KINDS
            .iter()
            .map(|(k, name)| (*k, (*name).to_owned()))
            .collect();
        if let Some(kind) = pixel::choice(ui, self.kind, &kinds) {
            self.kind = kind;
        }
        ui.horizontal(|ui| {
            let countries = distinct(finds.iter().map(|f| f.country.as_str()));
            menu(ui, "Country", &mut self.country, &countries, |c| {
                country_name(c)
            });
            let statuses: Vec<_> = FindStatus::ALL.to_vec();
            menu(ui, "Status", &mut self.status, &statuses, |s| {
                status_name(*s).into()
            });
        });
        ui.add_space(4.0);

        let mut shown: Vec<&Find> = finds
            .iter()
            .filter(|f| self.kind.is_none_or(|k| f.kind == k))
            .filter(|f| self.country.as_ref().is_none_or(|c| same(c, &f.country)))
            .filter(|f| self.status.is_none_or(|s| f.status == s))
            .collect();
        order(&mut shown, today);
        let go_to = self.go_to.take();
        ScrollArea::vertical()
            .id_salt("finds")
            .auto_shrink(false)
            .show(ui, |ui| {
                if shown.is_empty() {
                    quiet(ui, "Nothing matches these filters.");
                }
                for find in shown {
                    let chosen = go_to.as_ref() == Some(&find.id);
                    let rect = card(ui, |ui| {
                        find_card(ui, find, today, acts);
                        self.send_row(ui, find, can_ask, acts);
                    });
                    if chosen {
                        ui.scroll_to_rect(rect, Some(Align::TOP));
                    }
                }
                ui.add_space(12.0);
            });
    }

    /// Opens a find's email.
    pub fn read(&mut self, find: &Find) {
        self.letter = Some(Letter {
            id: find.id.clone(),
            subject: find.subject.clone().unwrap_or_default(),
            text: find.draft.clone().unwrap_or_default(),
        });
    }

    /// Under a find: how to send it, and the email itself when it's open.
    fn send_row(&mut self, ui: &mut Ui, find: &Find, can_ask: bool, acts: &mut Vec<Act>) {
        if find.status == FindStatus::Applied {
            return;
        }
        let email = find.email.as_deref().and_then(data::address);
        let page = web_link(find.apply.as_deref());
        if email.is_none() && page.is_none() {
            return;
        }
        let drafted = find.draft.as_ref().is_some_and(|d| !d.trim().is_empty());
        let open = self.letter.as_ref().is_some_and(|l| l.id == find.id);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if email.is_some() && (drafted || open) {
                let name = if open {
                    "Close email"
                } else {
                    "Read the email"
                };
                if pixel::button(ui, name, WARM, open).clicked() {
                    self.close_letter(acts);
                    if !open {
                        self.read(find);
                    }
                }
            } else if email.is_some() {
                let ask = ui.add_enabled_ui(can_ask, |ui| {
                    pixel::button(ui, "Write the email", PLAIN, false)
                });
                if ask
                    .inner
                    .on_hover_text("Claude drafts it with you")
                    .clicked()
                {
                    acts.push(Act::Write(find.id.clone()));
                }
            }
            if let Some(page) = page
                && pixel::button(ui, "Apply", WARM, false)
                    .on_hover_text(page)
                    .clicked()
            {
                acts.push(Act::Open(page.to_owned()));
            }
            let sent = pixel::button(ui, "I sent it", PLAIN, false);
            if sent
                .on_hover_text("Puts it on your map. Only after you really sent it")
                .clicked()
            {
                if open {
                    self.close_letter(acts);
                }
                acts.push(Act::Sent(find.id.clone()));
            }
        });
        let Some((letter, email)) = self.letter.as_mut().filter(|l| l.id == find.id).zip(email)
        else {
            return;
        };
        ui.add_space(6.0);
        wrapped(ui, &format!("To: {email}"), theme::TEXT);
        let width = ui.available_width() - 8.0;
        let subject = TextEdit::singleline(&mut letter.subject)
            .hint_text("Subject")
            .background_color(theme::RAISED)
            .margin(Margin::symmetric(10, 8))
            .desired_width(width);
        ui.add(subject);
        ui.add_space(4.0);
        let text = TextEdit::multiline(&mut letter.text)
            .background_color(theme::RAISED)
            .margin(Margin::symmetric(10, 8))
            .desired_rows(6)
            .desired_width(width);
        ui.add(text);
        quiet(
            ui,
            "Read it and make it yours. Nothing goes out until you press send there.",
        );
        ui.horizontal_wrapped(|ui| {
            if pixel::button(ui, "Open in Gmail", PLAIN, false).clicked() {
                acts.push(Act::Open(gmail(email, &letter.subject, &letter.text)));
            }
            if pixel::button(ui, "Open in mail app", PLAIN, false).clicked() {
                acts.push(Act::Mail(mailto(email, &letter.subject, &letter.text)));
            }
            if pixel::button(ui, "Copy", PLAIN, false).clicked() {
                acts.push(Act::Copy(letter.text.clone()));
            }
        });
    }

    /// Closes the email and keeps what the person changed.
    fn close_letter(&mut self, acts: &mut Vec<Act>) {
        if let Some(letter) = self.letter.take() {
            acts.push(Act::Draft(letter.id, letter.subject, letter.text));
        }
    }

    /// The degrees that ship with the app.
    fn degrees(&mut self, ui: &mut Ui, finds: &[Find], acts: &mut Vec<Act>) {
        let all = library::degrees();
        let levels: Vec<_> = std::iter::once(&KINDS[0])
            .chain(&KINDS[5..])
            .map(|(k, name)| (*k, (*name).to_owned()))
            .collect();
        if let Some(level) = pixel::choice(ui, self.level, &levels) {
            self.level = level;
        }
        let states = distinct(all.iter().map(|d| d.state.as_str()));
        ui.horizontal_wrapped(|ui| {
            menu(ui, "State", &mut self.state, &states, |s| s.clone());
        });
        ui.add_space(4.0);
        let shown: Vec<(usize, &Degree)> = all
            .iter()
            .enumerate()
            .filter(|(_, d)| self.level.is_none_or(|l| d.level == l))
            .filter(|(_, d)| self.state.as_ref().is_none_or(|s| same(s, &d.state)))
            .collect();
        ScrollArea::vertical()
            .id_salt("degrees")
            .auto_shrink(false)
            .show(ui, |ui| {
                let text = "Each one was read on its official page that day. Prices and rules \
                            change, so open the page before you count on one.";
                quiet(ui, text);
                if shown.is_empty() {
                    quiet(ui, "Nothing matches these filters.");
                }
                for (n, degree) in shown {
                    let kept = finds.iter().any(|f| {
                        f.kind == degree.level
                            && same(&f.place, &degree.name)
                            && f.url == degree.source
                    });
                    card(ui, |ui| degree_card(ui, n, degree, kept, acts));
                }
                ui.add_space(12.0);
            });
    }

    fn sources(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let sources = library::sources();
        if sources.is_empty() {
            quiet(ui, "The list of places is still empty in this version.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let kinds = distinct(sources.iter().map(|s| s.kind.as_str()));
            menu(ui, "Kind", &mut self.place_kind, &kinds, |k| capital(k));
            let countries = distinct(sources.iter().map(|s| s.country.as_str()));
            menu(ui, "Country", &mut self.place_country, &countries, |c| {
                country_name(c)
            });
        });
        ui.add_space(4.0);
        ScrollArea::vertical()
            .id_salt("sources")
            .auto_shrink(false)
            .show(ui, |ui| {
                let shown = sources
                    .iter()
                    .filter(|s| self.place_kind.as_ref().is_none_or(|k| same(k, &s.kind)))
                    .filter(|s| {
                        self.place_country
                            .as_ref()
                            .is_none_or(|c| same(c, &s.country))
                    });
                for source in shown {
                    card(ui, |ui| {
                        top_row(ui, &source.name, 90.0, |ui| {
                            open_button(ui, &source.url, acts)
                        });
                        let mut facts = vec![capital(&source.kind), country_name(&source.country)];
                        if !source.checked.is_empty() {
                            facts.push(format!("checked {}", show_checked(&source.checked)));
                        }
                        facts.retain(|f| !f.is_empty());
                        wrapped(ui, &facts.join(", "), theme::QUIET);
                        if !source.note.is_empty() {
                            wrapped(ui, &source.note, theme::TEXT);
                        }
                    });
                }
                ui.add_space(12.0);
            });
    }
}

fn degree_title(degree: &Degree) -> String {
    let kind = kind_name(degree.level);
    if degree.unit.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind}: {}", degree.unit)
    }
}

/// A degree from the app's list, as a find of the person's own.
pub fn to_find(degree: &Degree) -> Find {
    let text = |t: &str| Some(t.trim().to_owned()).filter(|t| !t.is_empty());
    let date = day(&degree.deadline);
    let mut note = vec![degree.catch.clone()];
    if date.is_none() && !degree.deadline.is_empty() {
        note.push(format!("Dates: {}", degree.deadline));
    }
    note.retain(|n| !n.trim().is_empty());
    Find {
        id: String::new(),
        title: degree_title(degree),
        place: degree.name.clone(),
        kind: degree.level,
        country: "US".into(),
        city: None,
        lat: None,
        lon: None,
        url: degree.source.clone(),
        deadline: date.map(|d| d.to_string()),
        pay: text(&degree.money),
        visa: text(&degree.who),
        fit: None,
        checked: degree.checked.clone(),
        status: FindStatus::Saved,
        note: text(&note.join(" ")),
        apply: text(&degree.apply),
        email: text(&degree.email),
        subject: None,
        draft: None,
        extra: Default::default(),
    }
}

fn degree_card(ui: &mut Ui, n: usize, degree: &Degree, kept: bool, acts: &mut Vec<Act>) {
    top_row(ui, &degree.name, 170.0, |ui| {
        if kept {
            ui.label(theme::read("Saved").color(theme::MINT));
        } else if pixel::button(ui, "Save", PLAIN, false).clicked() {
            acts.push(Act::Keep(n));
        }
        open_button(ui, &degree.source, acts);
    });
    let facts = format!("{}, {}", degree_title(degree), degree.state);
    wrapped(ui, &facts, theme::QUIET);
    for (name, text) in [
        ("Money", &degree.money),
        ("Who", &degree.who),
        ("How long", &degree.length),
        ("Dates", &show_checked(&degree.deadline)),
        ("Tests", &degree.tests),
        ("Fee", &degree.fee),
        ("The catch", &degree.catch),
    ] {
        if !text.trim().is_empty() {
            wrapped(ui, &format!("{name}: {text}"), theme::TEXT);
        }
    }
    let checked = format!("Checked {}", show_checked(&degree.checked));
    wrapped(ui, &checked, theme::QUIET);
}

/// Text for a link. Everything but plain letters and digits is written as %XX.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.replace("\r\n", "\n").replace('\n', "\r\n").bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// A new, unsent message in Gmail.
fn gmail(to: &str, subject: &str, text: &str) -> String {
    format!(
        "https://mail.google.com/mail/?view=cm&fs=1&to={}&su={}&body={}",
        encode(to),
        encode(subject),
        encode(text)
    )
}

fn mailto(to: &str, subject: &str, text: &str) -> String {
    let to = encode(to).replace("%40", "@");
    format!(
        "mailto:{to}?subject={}&body={}",
        encode(subject),
        encode(text)
    )
}

fn find_card(ui: &mut Ui, find: &Find, today: NaiveDate, acts: &mut Vec<Act>) {
    top_row(ui, &find.title, 232.0, |ui| {
        let toggles = [(FindStatus::Skipped, "Skip"), (FindStatus::Saved, "Save")];
        if find.status == FindStatus::Applied {
            ui.label(theme::read("Applied").color(theme::MINT));
        } else {
            for (status, name) in toggles {
                let on = find.status == status;
                let look = if on && status == FindStatus::Saved {
                    WARM
                } else {
                    PLAIN
                };
                let name = if on { status_name(status) } else { name };
                if pixel::button(ui, name, look, on).clicked() {
                    let next = if on { FindStatus::New } else { status };
                    acts.push(Act::Find(find.id.clone(), next));
                }
            }
        }
        open_button(ui, &find.url, acts);
    });
    let mut facts = vec![kind_name(find.kind).to_owned(), find.place.clone()];
    match find.city.as_deref() {
        Some(city) if !city.trim().is_empty() => facts.push(city.to_owned()),
        _ => facts.push(country_name(&find.country)),
    }
    facts.retain(|f| !f.trim().is_empty());
    wrapped(ui, &facts.join(", "), theme::QUIET);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        let (text, soon) = match &find.deadline {
            Some(text) => closing(text, today),
            None => ("No deadline given".into(), false),
        };
        let color = if soon { theme::LAMP } else { theme::TEXT };
        ui.label(
            RichText::new(text)
                .font(theme::pixel(theme::BODY))
                .color(color),
        );
        if let Some(fit) = find.fit {
            fit_squares(ui, fit.min(5));
        }
    });
    for (name, text) in [
        ("Pay", &find.pay),
        ("Visa", &find.visa),
        ("Note", &find.note),
    ] {
        if let Some(text) = text.as_deref().filter(|t| !t.trim().is_empty()) {
            wrapped(ui, &format!("{name}: {text}"), theme::TEXT);
        }
    }
    let checked = match find.checked.trim() {
        "" => "Not checked yet".to_owned(),
        text => format!("Checked {}", show_checked(text)),
    };
    wrapped(ui, &checked, theme::QUIET);
}

/// "Fit" and five squares.
fn fit_squares(ui: &mut Ui, fit: u8) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            RichText::new("Fit")
                .font(theme::pixel(theme::BODY))
                .color(theme::QUIET),
        );
        let u = pixel::unit(ui, 2.0);
        let (rect, response) = ui.allocate_exact_size(vec2(30.0 * u, 5.0 * u), Sense::hover());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{fit} of 5"))
        });
        let mut squares = pixel::Squares::new(u);
        let from = pixel::snap(ui, rect.min);
        for n in 0..5 {
            let color = if n < i32::from(fit) {
                theme::WARM
            } else {
                theme::RAISED
            };
            squares.block(from, n * 6, 0, 5, 5, color);
        }
        squares.paint(ui.painter());
    });
}

fn capital(text: &str) -> String {
    let mut letters = text.trim().chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

fn distinct<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for text in texts.map(str::trim).filter(|t| !t.is_empty()) {
        if !out.iter().any(|o| same(o, text)) {
            out.push(text.to_owned());
        }
    }
    out.sort_by_key(|t| t.to_lowercase());
    out
}

/// A button that shows the current filter and opens the others.
fn menu<T: Clone + PartialEq>(
    ui: &mut Ui,
    name: &str,
    now: &mut Option<T>,
    options: &[T],
    show: impl Fn(&T) -> String,
) {
    let label = now.as_ref().map_or("all".into(), &show);
    let look = if now.is_some() { WARM } else { PLAIN };
    let response = pixel::button(ui, &format!("{name}: {label}"), look, false);
    egui::Popup::menu(&response).show(|ui| {
        ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            if ui.button("All").clicked() {
                *now = None;
                ui.close();
            }
            for option in options {
                if ui.button(show(option)).clicked() {
                    *now = Some(option.clone());
                    ui.close();
                }
            }
        });
    });
}

pub fn wrapped(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(theme::read(text).color(color)).wrap());
}

/// A pixel panel as wide as the column. Returns its place.
pub fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> Rect {
    let back = ui.painter().add(egui::Shape::Noop);
    let margin = Margin {
        left: 16,
        right: 14,
        top: 11,
        bottom: 12,
    };
    let outer = Margin {
        right: 14,
        bottom: 8,
        ..Margin::ZERO
    };
    let frame = egui::Frame::new().inner_margin(margin).outer_margin(outer);
    let place = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        content(ui);
    });
    let rect = place.response.rect;
    let rect = Rect::from_min_max(rect.min, rect.max - vec2(outer.rightf(), outer.bottomf()));
    let shape = pixel::panel_shape(ui, rect, theme::SHADE.lerp_to_gamma(theme::RAISED, 0.55));
    ui.painter().set(back, shape);
    rect
}

/// A title that wraps, with `room` points kept free for buttons at the right.
fn top_row(ui: &mut Ui, title: &str, room: f32, buttons: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(width - room, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(width - room);
                ui.add_space(3.0);
                let text = RichText::new(title).font(theme::pixel(theme::TITLE));
                ui.add(egui::Label::new(text).wrap());
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Min), buttons);
    });
}

fn open_button(ui: &mut Ui, link: &str, acts: &mut Vec<Act>) {
    if let Some(link) = web_link(Some(link))
        && pixel::button(ui, "Open", PLAIN, false)
            .on_hover_text(link)
            .clicked()
    {
        acts.push(Act::Open(link.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(value: serde_json::Value) -> Find {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn closed_and_skipped_finds_sink() {
        let today = day("2026-01-10").unwrap();
        let finds = [
            find(serde_json::json!({"title": "closed", "kind": "job", "deadline": "2026-01-09"})),
            find(serde_json::json!({"title": "none", "kind": "job", "fit": 5})),
            find(serde_json::json!({"title": "skipped", "kind": "job", "status": "skipped"})),
            find(serde_json::json!({"title": "soon", "kind": "job", "deadline": "2026-01-10"})),
        ];
        let mut list: Vec<&Find> = finds.iter().collect();
        order(&mut list, today);
        let titles: Vec<_> = list.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["soon", "none", "closed", "skipped"]);
    }

    #[test]
    fn an_email_link_holds_only_what_it_should() {
        let link = mailto("a+b@c.example", "Hi & bye?", "One\n\u{e9}&cc=x@y.z");
        assert_eq!(
            link,
            "mailto:a%2Bb@c.example?subject=Hi%20%26%20bye%3F&body=One%0D%0A%C3%A9%26cc%3Dx%40y.z"
        );
        assert!(web_link(Some(&gmail("a@b.c", "x y", "z"))).is_some());
    }

    #[test]
    fn deadlines_in_words() {
        let today = day("2026-01-10").unwrap();
        assert_eq!(closing("2026-01-09", today).0, "Closed 9 Jan");
        assert_eq!(closing("2026-01-10", today), ("Closes today".into(), true));
        assert_eq!(
            closing("2026-02-10", today),
            ("31 days left, 10 Feb".into(), false)
        );
        assert_eq!(closing("rolling", today).0, "Deadline: rolling");
        assert_eq!(last_checked(&[]), "Nobody has scouted yet.");
    }
}
