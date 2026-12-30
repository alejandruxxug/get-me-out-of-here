//! Starts the real server and talks to it the way a client does.

use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("shot-map-mcp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("shots.json")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
    called: BTreeSet<String>,
}

impl Client {
    fn start(file: &Path) -> Self {
        // Another home folder, so a mistake here can never reach the person's own file.
        let mut child = Command::new(env!("CARGO_BIN_EXE_shot-map-mcp"))
            .arg("--data")
            .arg(file)
            .env("HOME", file.parent().unwrap())
            .env_remove("SHOT_MAP_DATA")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            input,
            output,
            next: 0,
            called: BTreeSet::new(),
        }
    }

    fn connect(file: &Path) -> Self {
        let mut client = Self::start(file);
        let hello = client.ask(
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "test", "version": "1"}}),
        );
        assert_eq!(hello["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(hello["result"]["serverInfo"]["name"], "shot-map");
        assert!(hello["result"]["capabilities"]["tools"].is_object());
        client.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        client
    }

    fn send(&mut self, line: &str) {
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let message: Value = serde_json::from_str(&line).expect("stdout has only messages");
        assert_eq!(message["jsonrpc"], "2.0");
        message
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.send(&message.to_string());
        let answer = self.read();
        assert_eq!(answer["id"], id);
        answer
    }

    fn call(&mut self, tool: &str, args: Value) -> Value {
        self.called.insert(tool.to_owned());
        let answer = self.ask("tools/call", json!({"name": tool, "arguments": args}));
        assert!(answer["error"].is_null(), "{answer}");
        answer["result"].clone()
    }

    fn ok(&mut self, tool: &str, args: Value) -> Value {
        let result = self.call(tool, args);
        assert_ne!(result["isError"], true, "{result}");
        assert!(!result["content"][0]["text"].as_str().unwrap().is_empty());
        assert!(result["structuredContent"].is_object());
        result["structuredContent"].clone()
    }

    fn refused(&mut self, tool: &str, args: Value) -> String {
        let result = self.call(tool, args);
        assert_eq!(result["isError"], true, "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    }

    fn stop(mut self) {
        drop(self.input.take());
        assert!(self.child.wait().unwrap().success());
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read(file: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

const OLD_FILE: &str = r#"{"home":{"city":"Lisbon","lat":38.72,"lon":-9.14,"flag":"pt"},"theme":"dark",
  "projects":[{"name":"Tiny Chess","stars":3}],
  "shots":[
    {"place":"Example Lab","what":"Research","city":"Zurich","lat":47.38,"lon":8.54,
     "sent":"2026-01-08","status":"todo","colour":"red","projects":["Tiny Chess"]},
    {"place":"Example Lab","what":"Thesis","city":"Remote","sent":"2026-01-09","status":"sent",
     "follow_up":"2026-01-23"}]}"#;

#[test]
fn every_tool_from_an_empty_folder() {
    let folder = Folder::new("all");
    let file = folder.0.join("new/shots.json");
    let mut c = Client::connect(&file);
    assert!(c.ask("ping", json!({}))["error"].is_null());

    let listed = c.ask("tools/list", json!({}))["result"]["tools"].clone();
    let names: BTreeSet<String> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().into())
        .collect();
    for tool in listed.as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        for hint in [
            "readOnlyHint",
            "destructiveHint",
            "idempotentHint",
            "openWorldHint",
        ] {
            assert!(tool["annotations"][hint].is_boolean());
        }
    }

    assert!(c.refused("list_shots", json!({})).contains("create_map"));
    assert!(!file.exists());
    let home = json!({"city": "Lisbon", "lat": 38.72, "lon": -9.14});
    c.ok("create_map", home.clone());
    let empty = fs::read_to_string(&file).unwrap();
    assert!(c.refused("create_map", home).contains("already"));
    assert!(
        c.refused("undo_last_change", json!({}))
            .contains("no change to undo")
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), empty);

    // Projects and shots.
    c.ok(
        "add_project",
        json!({"name": "Tiny Chess", "link": "https://example.com/chess"}),
    );
    c.ok(
        "add_project",
        json!({"name": "Bus Buddy", "about": "Buses"}),
    );
    assert!(
        c.refused("add_project", json!({"name": "tiny chess"}))
            .contains("already")
    );
    assert!(
        c.refused("add_project", json!({"name": "X", "link": "javascript:1"}))
            .contains("http")
    );
    let lab = json!({"place": "Example Lab", "what": "Research", "city": "Zurich", "lat": 47.38,
        "lon": 8.54, "sent": "2026-01-08", "follow_up": "2026-01-20", "projects": ["tiny chess"]});
    let added = c.ok("add_shot", lab.clone());
    assert_eq!(added["shot"]["id"], "example-lab-research");
    assert_eq!(added["shot"]["projects"], json!(["Tiny Chess"]));
    assert!(c.refused("add_shot", lab).contains("example-lab-research"));
    c.ok(
        "add_shot",
        json!({"place": "Example Lab", "what": "Thesis", "city": "remote"}),
    );
    c.ok(
        "add_shot",
        json!({"place": "Example Games", "city": "Remote", "status": "todo"}),
    );

    assert!(
        c.refused("get_shot", json!({"shot": "Example Lab"}))
            .contains("example-lab-thesis")
    );
    assert_eq!(
        c.ok("get_shot", json!({"shot": "Example games"}))["shot"]["position"],
        3
    );
    let shown = |c: &mut Client, args: Value| c.ok("list_shots", args)["shown"].clone();
    assert_eq!(shown(&mut c, json!({})), 3);
    assert_eq!(
        shown(&mut c, json!({"city": "REMOTE", "status": "sent"})),
        1
    );
    assert_eq!(
        shown(&mut c, json!({"project": "tiny chess", "text": "resea"})),
        1
    );
    assert_eq!(shown(&mut c, json!({"due_before": "2026-01-20"})), 0);
    assert_eq!(shown(&mut c, json!({"due_before": "2026-01-21"})), 1);
    assert!(
        c.refused("list_shots", json!({"project": "Nope"}))
            .contains("Tiny Chess")
    );
    let summary = c.ok("summary", json!({}));
    assert_eq!(summary["by_status"]["todo"], 1);
    assert_eq!(summary["overdue"][0]["id"], "example-lab-research");

    let shot = "example-lab-research";
    c.ok(
        "update_shot",
        json!({"shot": shot, "place": "Example Institute", "status": "replied",
        "follow_up": null, "note": "They want a call"}),
    );
    assert!(
        c.refused("update_shot", json!({"shot": shot, "city": "X"}))
            .contains("no `city`")
    );
    assert!(
        c.refused("update_shot", json!({"shot": shot}))
            .contains("at least one")
    );
    assert!(
        c.refused("move_shot", json!({"shot": shot, "city": "Berlin"}))
            .contains("together")
    );
    assert!(
        c.refused("move_shot", json!({"shot": shot, "position": 4}))
            .contains("1 to 3")
    );
    c.ok(
        "move_shot",
        json!({"shot": shot, "city": "Berlin", "lat": 52.52, "lon": 13.4,
        "position": 3}),
    );
    c.ok(
        "move_shot",
        json!({"shot": "example-lab-thesis", "remote": true}),
    );

    c.ok(
        "link_project",
        json!({"shot": shot, "project": "Bus Buddy"}),
    );
    assert!(
        c.refused("link_project", json!({"shot": shot, "project": "Z"}))
            .contains("Bus Buddy")
    );
    c.ok(
        "update_project",
        json!({"project": "Tiny Chess", "name": "Big Chess", "link": null}),
    );
    c.ok(
        "unlink_project",
        json!({"shot": shot, "project": "Bus Buddy"}),
    );
    let projects = c.ok("list_projects", json!({}));
    assert_eq!(projects["projects"][0]["shots"], json!([shot]));
    let gone = c.ok("remove_project", json!({"project": "Big Chess"}));
    assert_eq!(gone["unlinked_shots"], json!([shot]));
    c.ok("remove_shot", json!({"shot": "Example Games"}));
    c.ok("undo_last_change", json!({}));
    assert!(
        c.refused("undo_last_change", json!({}))
            .contains("already undone")
    );
    c.ok("remove_shot", json!({"shot": "Example Games"}));

    // To-dos.
    let id = "write-to-the-lab";
    let write = json!({"text": "Write to the lab", "due": "2026-03-01"});
    assert_eq!(c.ok("add_todo", write.clone())["todo"]["id"], id);
    assert!(c.refused("add_todo", write).contains("already on the list"));
    c.ok("add_todo", json!({"text": "Pack", "due": "2026-02-01"}));
    let listed = c.ok("list_todos", json!({}));
    assert_eq!(listed["todos"][0]["id"], "pack");
    assert_eq!(c.ok("summary", json!({}))["todos"][1]["id"], id);
    assert!(
        c.refused("update_todo", json!({"todo": id}))
            .contains("at least one")
    );
    let change = json!({"todo": "write to the LAB", "due": null, "done": true});
    let changed = c.ok("update_todo", change);
    assert!(changed["todo"]["due"].is_null() && changed["todo"]["done"].is_string());
    assert_eq!(c.ok("list_todos", json!({}))["open"], 1);
    let all = c.ok("list_todos", json!({"done": true}));
    assert_eq!(all["todos"].as_array().unwrap().len(), 2);
    c.ok("update_todo", json!({"todo": id, "done": false}));
    let more = json!({"todo": id, "steps": ["Find the address", "Send it"], "minutes": 20,
        "link": "https://example.com/lab", "tick_step": 2});
    c.ok("update_todo", more);
    let fewer = json!({"todo": id, "steps": ["Send it", "Wait"], "minutes": null});
    let todo = c.ok("update_todo", fewer)["todo"].clone();
    assert_eq!(
        todo["steps"],
        json!([{"text": "Send it", "done": true}, {"text": "Wait", "done": false}])
    );
    assert!(todo["minutes"].is_null() && todo["link"] == "https://example.com/lab");
    let wrong = c.refused("update_todo", json!({"todo": id, "tick_step": 3}));
    assert!(wrong.contains("no step 3"));
    let wrong = c.refused("update_todo", json!({"todo": id, "link": "javascript:1"}));
    assert!(wrong.contains("http"));
    c.ok("remove_todo", json!({"todo": id}));
    c.ok("remove_todo", json!({"todo": "Pack"}));
    assert!(
        c.refused("remove_todo", json!({"todo": "Pack"}))
            .contains("list_todos")
    );

    // Finds.
    let post = json!({"title": "Summer Intern", "place": "Example Robotics", "kind": "internship",
        "country": "de", "url": "https://example.com/jobs/1", "deadline": "2026-03-01", "fit": 4,
        "checked": "2026-01-05", "visa": "Says nothing"});
    let find = "example-robotics-summer-intern";
    assert_eq!(c.ok("add_find", post.clone())["find"]["id"], find);
    assert!(c.refused("add_find", post).contains(find));
    let mut other = json!({"title": "Grant", "place": "Example Fund", "kind": "scholarship",
        "country": "any", "url": "http://example.com/grant"});
    assert!(c.refused("add_find", other.clone()).contains("https://"));
    other["url"] = json!("https://example.com/grant");
    c.ok("add_find", other);
    let shown = |c: &mut Client, args: Value| c.ok("list_finds", args)["shown"].clone();
    assert_eq!(shown(&mut c, json!({"country": "DE"})), 2);
    assert_eq!(shown(&mut c, json!({"country": "US", "status": "new"})), 1);
    assert_eq!(
        shown(&mut c, json!({"min_fit": 4, "kind": "internship"})),
        1
    );
    assert_eq!(shown(&mut c, json!({"min_fit": 5})), 0);
    assert_eq!(
        shown(
            &mut c,
            json!({"deadline_before": "2026-03-02", "text": "INTERN"})
        ),
        1
    );
    let half = c.refused(
        "update_find",
        json!({"find": find, "city": "Berlin", "lat": 52.52}),
    );
    assert!(half.contains("both"));
    c.ok(
        "update_find",
        json!({"find": find, "status": "saved", "city": "Berlin", "lat": 52.52,
        "lon": 13.4, "visa": null}),
    );
    assert_eq!(
        c.ok("summary", json!({}))["new_finds"][0]["id"],
        "example-fund-grant"
    );
    let mail = json!({"find": find, "email": "jobs@example.com", "subject": "Hello", "draft": "Hi!\n\nBye"});
    assert_eq!(c.ok("update_find", mail)["find"]["draft"], "Hi!\n\nBye");
    for bad in [
        json!({"find": find, "email": "a@b.c?bcc=d@e.f"}),
        json!({"find": find, "apply": "javascript:alert(1)"}),
        json!({"find": find, "subject": "a\nb"}),
    ] {
        c.refused("update_find", bad);
    }
    let sent = json!({"find": find, "to": "jobs@example.com", "sent": "2026-01-10"});
    let made = c.ok("find_to_shot", sent.clone());
    assert_eq!(made["shot"]["id"], find);
    assert_eq!(made["find"]["status"], "applied");
    assert!(c.refused("find_to_shot", sent).contains("already"));
    let sent = json!({"find": "Grant", "to": "portal", "sent": "2026-01-10"});
    assert!(c.refused("find_to_shot", sent).contains("no city"));
    c.ok("remove_find", json!({"find": "https://example.com/grant/"}));

    // The pathway, with whatever the real guide holds.
    assert!(c.refused("get_pathway", json!({})).contains("no goal"));
    assert!(
        c.refused("mark_step", json!({"step": "nope"}))
            .contains("no step")
    );
    let guide: Value = serde_json::from_str(include_str!("../assets/pathways.json")).unwrap();
    let country = &guide["countries"][0];
    let code = country["code"].as_str().unwrap_or("US");
    c.ok("set_goal", json!({"country": code.to_lowercase()}));
    let mut done = json!([]);
    if let Some(step) = country["routes"][0]["steps"][0]["id"].as_str() {
        c.ok("mark_step", json!({"step": step}));
        done = json!([step]);
        let shown = c.ok("get_pathway", json!({}));
        assert_eq!(shown["country"]["routes"][0]["steps"][0]["done"], true);
        c.ok("unmark_step", json!({"step": step}));
        c.ok("mark_step", json!({"step": step}));
    } else {
        assert!(
            c.refused("unmark_step", json!({"step": "nope"}))
                .contains("no step")
        );
    }

    assert_eq!(c.called, names, "every tool was called");
    c.stop();
    let mut want = json!({
        "home": {"city": "Lisbon", "lat": 38.72, "lon": -9.14},
        "goal": code,
        "steps_done": done,
        "projects": [{"name": "Bus Buddy", "about": "Buses"}],
        "shots": [
            {"id": "example-lab-thesis", "place": "Example Lab", "what": "Thesis",
             "city": "Remote", "to": "", "sent": "", "status": "sent"},
            {"id": shot, "place": "Example Institute", "what": "Research", "city": "Berlin",
             "lat": 52.52, "lon": 13.4, "to": "", "sent": "2026-01-08", "status": "replied",
             "note": "They want a call"},
            {"id": find, "place": "Example Robotics", "what": "Summer Intern", "city": "Berlin",
             "lat": 52.52, "lon": 13.4, "to": "jobs@example.com", "sent": "2026-01-10",
             "status": "sent"},
        ],
        "finds": [
            {"id": find, "title": "Summer Intern", "place": "Example Robotics",
             "kind": "internship", "country": "DE", "city": "Berlin", "lat": 52.52, "lon": 13.4,
             "url": "https://example.com/jobs/1", "deadline": "2026-03-01", "fit": 4,
             "checked": "2026-01-05", "status": "applied", "email": "jobs@example.com",
             "subject": "Hello", "draft": "Hi!\n\nBye"},
        ],
    });
    if done == json!([]) {
        want.as_object_mut().unwrap().remove("steps_done");
    }
    assert_eq!(read(&file), want);
}

#[test]
fn an_old_file_keeps_what_it_has_and_undo_is_careful() {
    let folder = Folder::new("old");
    let file = folder.file();
    fs::write(&file, OLD_FILE).unwrap();
    let mut c = Client::connect(&file);

    assert_eq!(
        c.ok("list_shots", json!({}))["shots"][1]["id"],
        "example-lab-thesis"
    );
    assert!(
        c.refused("remove_shot", json!({"shot": "Example Lab"}))
            .starts_with("2 shots")
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        OLD_FILE,
        "reading writes nothing"
    );

    c.ok(
        "update_shot",
        json!({"shot": "example-lab-research", "status": "yes"}),
    );
    let mut want: Value = serde_json::from_str(OLD_FILE).unwrap();
    want["shots"][0]["status"] = json!("yes");
    want["shots"][0]["id"] = json!("example-lab-research");
    want["shots"][1]["id"] = json!("example-lab-thesis");
    for shot in 0..2 {
        want["shots"][shot]["to"] = json!("");
    }
    want["projects"][0]["about"] = json!("");
    assert_eq!(read(&file), want);

    // Another session asks first; the one that made the change doesn't have to.
    let mut other = Client::connect(&file);
    assert!(
        other
            .refused("undo_last_change", json!({}))
            .contains("another session")
    );
    assert_eq!(read(&file), want);
    c.ok("undo_last_change", json!({}));
    want["shots"][0]["status"] = json!("todo");
    assert_eq!(read(&file), want);
    c.ok("remove_shot", json!({"shot": "example-lab-thesis"}));
    other.ok("undo_last_change", json!({"from_another_session": true}));
    assert_eq!(read(&file), want);

    // Somebody edits by hand after our change: undo must not lose that.
    c.ok("remove_shot", json!({"shot": "example-lab-thesis"}));
    let mut newer = read(&file);
    newer["theme"] = json!("light");
    fs::write(&file, newer.to_string()).unwrap();
    assert!(
        c.refused("undo_last_change", json!({}))
            .contains("changed since")
    );
    assert_eq!(read(&file), newer);
}

#[test]
fn two_servers_lose_nothing() {
    let folder = Folder::new("two");
    let file = folder.file();
    fs::write(&file, OLD_FILE).unwrap();
    std::thread::scope(|scope| {
        for name in ["A", "B"] {
            let file = &file;
            scope.spawn(move || {
                let mut c = Client::connect(file);
                for n in 0..40 {
                    c.ok(
                        "add_shot",
                        json!({"place": format!("{name}{n}"), "city": "Remote"}),
                    );
                }
                c.stop();
            });
        }
    });
    let shots = read(&file)["shots"].as_array().unwrap().clone();
    let ids: BTreeSet<_> = shots.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!((shots.len(), ids.len()), (82, 82));
}

#[test]
fn bad_lines_and_odd_requests_do_not_stop_it() {
    let folder = Folder::new("lines");
    let file = folder.file();
    fs::write(&file, OLD_FILE).unwrap();
    let mut c = Client::connect(&file);
    for line in [
        "not json",
        "{\"jsonrpc\":\"2.0\",\"id\":",
        "",
        "\u{1F980}",
        "][",
    ] {
        c.send(line);
    }
    c.send("{\"foo\":\"bar\"}");
    assert_eq!(c.read()["error"]["code"], -32600);
    let unknown = c.ask("tools/call", json!({"name": "send_email", "arguments": {}}));
    assert_eq!(unknown["error"]["code"], -32602);
    assert!(c.ask("no/such/method", json!({}))["error"]["code"].is_number());
    assert_eq!(c.ok("list_shots", json!({}))["total"], 2);

    // What was asked before the input closes is still answered.
    c.send(r#"{"jsonrpc":"2.0","id":900,"method":"tools/call","params":{"name":"summary"}}"#);
    drop(c.input.take());
    assert_eq!(c.read()["id"], 900);
    c.stop();
}

#[test]
fn a_client_without_a_handshake_works() {
    let folder = Folder::new("modern");
    let file = folder.file();
    fs::write(&file, OLD_FILE).unwrap();
    let meta = |version: &str| {
        json!({"io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {}})
    };
    let mut c = Client::start(&file);
    let found = c.ask("server/discover", json!({"_meta": meta("2026-07-28")}));
    let versions = found["result"]["supportedVersions"]
        .as_array()
        .unwrap()
        .clone();
    assert!(versions.contains(&json!("2026-07-28")) && versions.contains(&json!("2025-11-25")));
    let tools = c.ask("tools/list", json!({"_meta": meta("2026-07-28")}));
    assert_eq!(tools["result"]["resultType"], "complete");
    assert!(tools["result"]["ttlMs"].is_number() && tools["result"]["cacheScope"].is_string());
    let call = json!({"name": "summary", "arguments": {}, "_meta": meta("2026-07-28")});
    assert_eq!(
        c.ask("tools/call", call)["result"]["structuredContent"]["total"],
        2
    );
    let old = c.ask("tools/list", json!({"_meta": meta("1900-01-01")}));
    assert_eq!(old["error"]["code"], -32022);
}

#[test]
fn a_broken_file_is_left_untouched() {
    let folder = Folder::new("broken");
    let file = folder.file();
    let broken = &OLD_FILE[..OLD_FILE.len() - 3];
    fs::write(&file, broken).unwrap();
    let mut c = Client::connect(&file);
    for (tool, args) in [
        ("list_shots", json!({})),
        ("add_shot", json!({"place": "P", "city": "Remote"})),
        ("undo_last_change", json!({})),
    ] {
        let said = c.refused(tool, args);
        assert!(said.contains("There is a mistake in"), "{said}");
    }
    let home = json!({"city": "Lisbon", "lat": 38.72, "lon": -9.14});
    assert!(c.refused("create_map", home).contains("already"));
    assert_eq!(fs::read_to_string(&file).unwrap(), broken);
}

#[cfg(unix)]
#[test]
fn links_and_permissions_survive() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let folder = Folder::new("link");
    let (file, real) = (folder.file(), folder.0.join("private.json"));
    fs::write(&real, OLD_FILE).unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
    symlink(&real, &file).unwrap();
    let mut c = Client::connect(&file);
    c.ok("remove_shot", json!({"shot": "example-lab-thesis"}));
    assert!(fs::symlink_metadata(&file).unwrap().is_symlink());
    assert_eq!(read(&real)["shots"].as_array().unwrap().len(), 1);
    for private in [&real, &folder.0.join("private.json.undo")] {
        assert_eq!(
            fs::metadata(private).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
