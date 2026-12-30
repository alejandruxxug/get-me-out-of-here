//! The shots file: what was sent, where, and what happened next.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::HashSet,
    fs,
    io::{ErrorKind, Write},
    path::Path,
};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Sent,
    Auto,
    Todo,
    Replied,
    Yes,
    No,
}

impl Status {
    pub const ALL: [Status; 6] = [
        Status::Sent,
        Status::Auto,
        Status::Todo,
        Status::Replied,
        Status::Yes,
        Status::No,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Status::Sent => "Waiting",
            Status::Auto => "Auto-reply",
            Status::Todo => "Needs you",
            Status::Replied => "Replied",
            Status::Yes => "Yes!",
            Status::No => "No",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Home {
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Shot {
    /// Short and unique, like `example-lab-summer-research`. Filled in when it's missing, and
    /// never changed after that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub place: String,
    #[serde(default)]
    pub what: String,
    pub city: String,
    /// Leave lat and lon out for remote jobs: they show in the list, not on the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub sent: String,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Names of the projects this shot talks about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    /// Unknown fields survive a save.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Shot {
    /// The same entry, whatever its status is now.
    pub fn is_same(&self, other: &Shot) -> bool {
        let key = |s: &Shot| [&s.place, &s.what, &s.to, &s.city, &s.sent].map(String::clone);
        key(self) == key(other)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindKind {
    Job,
    Internship,
    Scholarship,
    Program,
    Bachelors,
    Masters,
    Phd,
    Transfer,
}

impl FindKind {
    pub const ALL: [FindKind; 8] = [
        FindKind::Job,
        FindKind::Internship,
        FindKind::Scholarship,
        FindKind::Program,
        FindKind::Bachelors,
        FindKind::Masters,
        FindKind::Phd,
        FindKind::Transfer,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FindStatus {
    #[default]
    New,
    Saved,
    Skipped,
    Applied,
}

impl FindStatus {
    pub const ALL: [FindStatus; 4] = [
        FindStatus::New,
        FindStatus::Saved,
        FindStatus::Skipped,
        FindStatus::Applied,
    ];
}

/// An opportunity that was found but not applied to yet. Its text comes from the web.
#[derive(Clone, Serialize, Deserialize)]
pub struct Find {
    /// Short and unique. Never empty after `load`, which fills it in like a shot's.
    #[serde(default)]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub place: String,
    pub kind: FindKind,
    /// A code like "US", or "any".
    #[serde(default)]
    pub country: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
    #[serde(default)]
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pay: Option<String>,
    /// What the posting says about visas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visa: Option<String>,
    /// From 1 to 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<u8>,
    /// The day somebody last looked at the posting.
    #[serde(default)]
    pub checked: String,
    #[serde(default)]
    pub status: FindStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The page with the application form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apply: Option<String>,
    /// The address to write to, as their own page shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The email, written but not sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One plain email address, or nothing. It ends up in a link, so odd ones are left out.
pub fn address(text: &str) -> Option<&str> {
    let text = text.trim();
    let (name, host) = text.split_once('@')?;
    let plain = |t: &str, more: &str| {
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    let dots = host.contains('.') && host.split('.').all(|part| !part.is_empty());
    (plain(name, "._%+-") && plain(host, ".-") && dots).then_some(text)
}

/// The person sent it: the find goes on the map as a shot. Returns the day to write again.
pub fn sent(data: &mut Data, id: &str, today: chrono::NaiveDate) -> Result<String, String> {
    let find = data.finds.iter_mut().find(|f| f.id == id);
    let find = find.ok_or("That find is no longer in the file.")?;
    if find.status == FindStatus::Applied {
        return Err("That one is already on the map.".into());
    }
    let email = find.email.as_deref().and_then(address);
    let written = find.draft.as_ref().is_some_and(|d| !d.trim().is_empty());
    let to = match (email, &find.apply) {
        (Some(email), None) => email.to_owned(),
        (Some(email), _) if written => email.to_owned(),
        (_, Some(page)) => page.clone(),
        _ => find.url.clone(),
    };
    let next = (today + chrono::Days::new(14)).to_string();
    let city = find.city.clone().filter(|c| !c.trim().is_empty());
    let shot = Shot {
        id: None,
        place: if find.place.is_empty() {
            find.title.clone()
        } else {
            find.place.clone()
        },
        what: find.title.clone(),
        lat: city.as_ref().and(find.lat),
        lon: city.as_ref().and(find.lon),
        city: city.unwrap_or_else(|| "Remote".into()),
        to,
        sent: today.to_string(),
        status: Status::Sent,
        follow_up: Some(next.clone()),
        note: None,
        projects: vec![],
        extra: Map::new(),
    };
    find.status = FindStatus::Applied;
    data.shots.push(shot);
    fill_ids(data);
    Ok(next)
}

/// A small part of a to-do.
#[derive(Clone, Serialize, Deserialize)]
pub struct TodoStep {
    pub text: String,
    #[serde(default)]
    pub done: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl TodoStep {
    pub fn new(text: String) -> Self {
        TodoStep {
            text,
            done: false,
            extra: Map::new(),
        }
    }
}

/// Something the person has to do themselves.
#[derive(Clone, Serialize, Deserialize)]
pub struct Todo {
    /// Short and unique. Never empty after `load`, which fills it in like a shot's.
    #[serde(default)]
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// About how long it takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// The page where it happens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<TodoStep>,
    /// The day it was finished. Not there while it's open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Todo {
    pub fn new(text: String, due: Option<String>) -> Self {
        Todo {
            id: String::new(),
            text,
            due,
            note: None,
            minutes: None,
            link: None,
            steps: vec![],
            done: None,
            extra: Map::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Data {
    pub home: Home,
    /// The goal country's code, like "US".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// Ids of the finished steps in `library::pathways()`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps_done: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Project>,
    pub shots: Vec<Shot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finds: Vec<Find>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub todos: Vec<Todo>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Lowercase letters and digits with single dashes between the words.
fn slug(text: &str) -> String {
    let dashed = text
        .to_lowercase()
        .replace(|c: char| !c.is_alphanumeric(), "-");
    let mut out = String::new();
    for word in dashed.split('-').filter(|w| !w.is_empty()) {
        if !out.is_empty() && out.chars().count() + word.chars().count() > 48 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.extend(word.chars().take(48));
    }
    out
}

/// A readable id nobody has yet.
fn new_id(name: &str, taken: &mut HashSet<String>) -> String {
    let mut base = slug(name);
    if base.is_empty() {
        base = "item".into();
    }
    let mut id = base.clone();
    let mut n = 1;
    while !taken.insert(id.clone()) {
        n += 1;
        id = format!("{base}-{n}");
    }
    id
}

/// Gives every shot, find and to-do without an id a new one. If two have the same id, the first keeps it.
pub fn fill_ids(data: &mut Data) {
    let mut taken = HashSet::new();
    for shot in &mut data.shots {
        shot.id = shot
            .id
            .take()
            .filter(|id| !id.trim().is_empty() && taken.insert(id.clone()));
    }
    for shot in data.shots.iter_mut().filter(|s| s.id.is_none()) {
        let what = if shot.what.trim().is_empty() {
            &shot.city
        } else {
            &shot.what
        };
        shot.id = Some(new_id(&format!("{} {what}", shot.place), &mut taken));
    }
    let mut taken = HashSet::new();
    for find in &mut data.finds {
        if find.id.trim().is_empty() || !taken.insert(find.id.clone()) {
            find.id.clear();
        }
    }
    for find in data.finds.iter_mut().filter(|f| f.id.is_empty()) {
        find.id = new_id(&format!("{} {}", find.place, find.title), &mut taken);
    }
    let mut taken = HashSet::new();
    for todo in &mut data.todos {
        if todo.id.trim().is_empty() || !taken.insert(todo.id.clone()) {
            todo.id.clear();
        }
    }
    for todo in data.todos.iter_mut().filter(|t| t.id.is_empty()) {
        todo.id = new_id(&todo.text, &mut taken);
    }
}

/// Reads the file. Shots without an id get one in memory, the same one the next write saves.
/// The error is a sentence that can be shown to the person as it is.
pub fn load(path: &Path) -> Result<Data, String> {
    let name = path.display();
    let text = fs::read_to_string(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => format!("There is no shots file at {name}."),
        _ => format!("{name} can't be opened: {e}."),
    })?;
    let mut data: Data = serde_json::from_str(&text).map_err(|e| {
        let (line, column) = (e.line(), e.column());
        let full = e.to_string();
        let what = full.split(" at line ").next().unwrap_or(&full);
        format!("There is a mistake in {name}, near line {line}, column {column}: {what}.")
    })?;
    let valid = |lat: f64, lon: f64| lat.abs() <= 90.0 && lon.abs() <= 180.0;
    if !valid(data.home.lat, data.home.lon) {
        return Err(format!(
            "The home coordinates in {name} are not a place on Earth."
        ));
    }
    let wrong = |f: &&Find| !valid(f.lat.unwrap_or(0.0), f.lon.unwrap_or(0.0));
    if let Some(find) = data.finds.iter().find(wrong) {
        return Err(format!(
            "The coordinates of \u{201c}{}\u{201d} in {name} are not a place on Earth.",
            find.title
        ));
    }
    let wrong = |s: &&Shot| !valid(s.lat.unwrap_or(0.0), s.lon.unwrap_or(0.0));
    if let Some(shot) = data.shots.iter().find(wrong) {
        return Err(format!(
            "The coordinates of \u{201c}{}\u{201d} in {name} are not a place on Earth.",
            shot.place
        ));
    }
    fill_ids(&mut data);
    Ok(data)
}

/// Starts a new file, and never touches one that is already there.
pub fn create(path: &Path, data: &Data) -> Result<(), String> {
    let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())? + "\n";
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}.", folder.display()))?;
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => {
            format!(
                "There is already something at {}. Nothing was changed.",
                path.display()
            )
        }
        _ => format!("{} can't be created: {e}.", path.display()),
    })?;
    file.write_all(json.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| e.to_string())
}

/// Every change goes through here: lock, re-read, change, swap the file in one step. An edit
/// made by the app or by another agent in the meantime is not lost, and a failed change
/// writes nothing.
pub fn edit<T>(
    path: &Path,
    change: impl FnOnce(&mut Data) -> Result<T, String>,
) -> Result<(Data, T), String> {
    let text = |e: std::io::Error| e.to_string();
    let real = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let lock = fs::File::create(real.with_extension("json.lock")).map_err(text)?;
    lock.lock().map_err(text)?;
    let mut data = load(&real)?;
    let out = change(&mut data)?;
    fill_ids(&mut data);
    let json = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())? + "\n";
    let tmp = real.with_extension("json.tmp");
    let mut file = fs::File::create(&tmp).map_err(text)?;
    // A file only its owner can read stays that way.
    file.set_permissions(fs::metadata(&real).map_err(text)?.permissions())
        .map_err(text)?;
    file.write_all(json.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(text)?;
    fs::rename(&tmp, &real).map_err(text)?;
    Ok((data, out))
}

pub fn set_status(path: &Path, shot: &Shot, status: Status) -> Result<Data, String> {
    let same = |s: &&mut Shot| {
        s.place == shot.place && s.what == shot.what && s.to == shot.to && s.sent == shot.sent
    };
    let (data, ()) = edit(path, |data| {
        let found = data.shots.iter_mut().find(same);
        found.ok_or("That shot is no longer in the file")?.status = status;
        Ok(())
    })?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_loads() {
        let data: Data = serde_json::from_str(include_str!("../assets/sample.json")).unwrap();
        assert!(data.shots.iter().any(|s| s.lat.is_none()));
    }

    #[test]
    fn status_change_keeps_everything_else() {
        let path = std::env::temp_dir().join(format!("shot-map-{}.json", std::process::id()));
        let text = r#"{"home":{"city":"A","lat":0,"lon":0},"mine":1,
            "shots":[{"place":"P","what":"W","city":"C","status":"sent","colour":"red"},
                     {"place":"P","what":"X","city":"C","status":"sent"}]}"#;
        fs::write(&path, text).unwrap();
        let shot = load(&path).unwrap().shots[1].clone();
        set_status(&path, &shot, Status::Yes).unwrap();
        let after = load(&path).unwrap();
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("json.lock")).unwrap();
        assert!(after.shots[0].status == Status::Sent && after.shots[1].status == Status::Yes);
        assert_eq!(after.shots[0].extra["colour"], "red");
        assert_eq!(after.extra["mine"], 1);
    }

    #[test]
    fn ids_are_filled_in_once_and_never_change() {
        let path = std::env::temp_dir().join(format!("shot-map-ids-{}.json", std::process::id()));
        let text = r#"{"home":{"city":"A","lat":0,"lon":0,"flag":"x"},"shots":[
            {"place":"\u00c9cole & Co.","what":"Summer, 2026","city":"C","status":"sent"},
            {"id":"mine","place":"P","city":"C","status":"sent"},
            {"place":"\u00c9cole Co","what":"summer 2026","city":"C","status":"sent"},
            {"id":"mine","place":"P","city":"Lima","status":"sent"},
            {"place":"!!!","city":"-","status":"sent"}],
            "finds":[{"title":"Summer Intern","place":"Lab","kind":"internship","age":1},
                     {"title":"Summer intern","place":"Lab","kind":"job","fit":4}]}"#;
        fs::write(&path, text).unwrap();
        let ids = |d: &Data| {
            d.shots
                .iter()
                .map(|s| s.id.clone().unwrap())
                .collect::<Vec<_>>()
        };
        let first = load(&path).unwrap();
        let want = [
            "\u{e9}cole-co-summer-2026",
            "mine",
            "\u{e9}cole-co-summer-2026-2",
            "p-lima",
            "item",
        ];
        assert_eq!(ids(&first), want);
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        assert_eq!(first.finds[1].id, "lab-summer-intern-2");
        assert!(first.finds[0].status == FindStatus::New && first.goal.is_none());
        edit(&path, |data| {
            data.shots[0].place = "Renamed".into();
            data.shots.swap(0, 2);
            Ok(())
        })
        .unwrap();
        let after = load(&path).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("json.lock")).unwrap();
        assert_eq!(ids(&after), [want[2], want[1], want[0], want[3], want[4]]);
        assert!(saved.contains("\"flag\": \"x\"") && saved.contains(want[0]));
        assert!(after.finds[0].id == "lab-summer-intern" && after.finds[0].extra["age"] == 1);
    }

    #[test]
    fn the_right_twin_changes() {
        let path = std::env::temp_dir().join(format!("shot-map-twin-{}.json", std::process::id()));
        let text = r#"{"home":{"city":"A","lat":0,"lon":0},"shots":[
            {"place":"P","city":"C","sent":"2026-01-01","lat":-75.5812,"status":"sent"},
            {"place":"P","city":"C","sent":"2026-02-01","status":"sent"}]}"#;
        fs::write(&path, text).unwrap();
        let shot = load(&path).unwrap().shots[1].clone();
        let after = set_status(&path, &shot, Status::No).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("json.lock")).unwrap();
        assert!(after.shots[0].status == Status::Sent && after.shots[1].status == Status::No);
        assert!(saved.contains("-75.5812,"));
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let path = std::env::temp_dir().join(format!("shot-map-bad-{}.json", std::process::id()));
        let sample: Data = serde_json::from_str(include_str!("../assets/sample.json")).unwrap();
        fs::write(&path, "{ \"home\": ").unwrap();
        assert!(load(&path).err().unwrap().contains("near line 1"));
        assert!(set_status(&path, &sample.shots[0], Status::Yes).is_err());
        let after = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("json.lock")).unwrap();
        assert_eq!(after, "{ \"home\": ");
    }

    #[test]
    fn a_sent_find_lands_on_the_map_once() {
        let mut data: Data = serde_json::from_str(include_str!("../assets/sample.json")).unwrap();
        let (id, shots) = (data.finds[0].id.clone(), data.shots.len());
        let today = "2026-01-10".parse().unwrap();
        assert_eq!(sent(&mut data, &id, today).unwrap(), "2026-01-24");
        assert!(sent(&mut data, &id, today).is_err());
        assert_eq!(data.shots.len(), shots + 1);
        assert!(data.finds[0].status == FindStatus::Applied);
        assert!(data.shots[shots].id.is_some() && data.shots[shots].lat.is_some());
    }

    #[test]
    fn only_plain_addresses_count() {
        assert_eq!(
            address(" grad.info@cs.example.edu "),
            Some("grad.info@cs.example.edu")
        );
        for bad in [
            "",
            "a@b",
            "a@b..c",
            "a@b.c?bcc=x@y.z",
            "a@b.c,d@e.f",
            "a b@c.d",
            "a@b@c.d",
        ] {
            assert_eq!(address(bad), None, "{bad}");
        }
    }
}
