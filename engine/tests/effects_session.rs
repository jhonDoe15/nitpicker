//! A build session given one `effects-module` request per module writes, in any arrival order, the `effects.json`
//! and the dump the `effects` command writes for the same modules, and analyses a module whose dependency failed
//! or never arrived as the command does without that dependency.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects")
}

fn classes(folder: &str) -> String {
    root().join("classes").join(folder).to_str().expect("text").to_string()
}

fn work(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("effects-session")
        .join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("work folder");
    folder
}

fn module(id: &str, main: &str, classpath: &[&str], dependency: &[&str], needs: &[&str]) -> Value {
    json!({ "id": id, "main": [main], "classpath": classpath, "dependency": dependency, "needs": needs,
            "resources": [root().join("resources")] })
}

fn homes() -> Vec<Value> {
    let (stubs, client, store) = (classes("stubs"), classes("homes/client"), classes("homes/store"));
    let helper = classes("homes/helper");
    vec![
        module("caller", &classes("homes/caller"), &[&helper], &[&helper], &["helper"]),
        module("helper", &helper, &[&stubs, &client, &store], &[&store], &["store"]),
        module("store", &store, &[&stubs, &client], &[], &[]),
    ]
}

fn shop() -> Vec<Value> {
    let (stubs, library) = (classes("stubs"), classes("library"));
    vec![
        module("library", &library, &[&stubs], &[], &[]),
        module(
            "shop",
            &classes("module"),
            &[&stubs, &library],
            &[&library],
            &["library"],
        ),
    ]
}

fn placed(module: &Value, folder: &Path) -> Value {
    let id = module["id"].as_str().expect("id");
    let mut module = module.clone();
    module["output"] = json!(folder.join(format!("{id}.json")));
    module["dump"] = json!(folder.join(format!("{id}.dump")));
    module
}

fn engine() -> Command {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
}

/// What the command writes for the modules: the report and the dump of each.
fn command(folder: &Path, modules: &[Value], arguments: &[&str]) {
    let modules: Vec<Value> = modules.iter().map(|module| placed(module, folder)).collect();
    let request = folder.join("request.json");
    std::fs::write(&request, json!({ "modules": modules }).to_string()).expect("request");
    let run = engine()
        .args(arguments)
        .arg("effects")
        .arg(&request)
        .output()
        .expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

fn session(inbox: &Path, arguments: &[&str]) -> Child {
    let child = engine()
        .args(arguments)
        .args(["session", "--idle-seconds", "150", "--inbox"])
        .arg(inbox)
        .spawn()
        .expect("session starts");
    waits(|| inbox.join("session.json").is_file(), "session.json");
    child
}

fn waits(done: impl Fn() -> bool, what: &str) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(120), "no {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn send(inbox: &Path, module: &Value, folder: &Path) {
    submit(inbox, &placed(module, folder));
}

fn submit(inbox: &Path, request: &Value) {
    let id = request["id"].as_str().expect("id");
    let part = inbox.join(format!("{id}.effects-module.json.part"));
    std::fs::write(&part, request.to_string()).expect("request");
    std::fs::rename(&part, inbox.join(format!("{id}.effects-module.json"))).expect("renamed");
}

fn answer(inbox: &Path, id: &str) -> Value {
    let path = inbox.join(format!("{id}.answer.json"));
    waits(|| path.is_file(), &format!("answer for {id}"));
    serde_json::from_str(&std::fs::read_to_string(path).expect("answer")).expect("json")
}

fn finish(inbox: &Path, mut child: Child) {
    std::fs::write(inbox.join("finish"), "").expect("finish");
    assert!(child.wait().expect("ends").success());
}

fn assert_same(wanted: &Path, found: &Path, ids: &[&str]) {
    for file in ids.iter().flat_map(|id| [format!("{id}.json"), format!("{id}.dump")]) {
        let read = |folder: &Path| std::fs::read_to_string(folder.join(&file)).unwrap_or_else(|_| panic!("{file}"));
        assert_eq!(read(wanted), read(found), "{file}");
    }
}

fn every_order(count: usize) -> Vec<Vec<usize>> {
    if count == 0 {
        return vec![Vec::new()];
    }
    let shorter = every_order(count - 1);
    let insert = |order: &Vec<usize>, at: usize| {
        let mut order = order.clone();
        order.insert(at, count - 1);
        order
    };
    shorter
        .iter()
        .flat_map(|order| (0..count).map(|at| insert(order, at)))
        .collect()
}

#[test]
fn every_arrival_order_equals_the_command() {
    for (name, modules) in [("homes", homes()), ("shop", shop())] {
        let folder = work(name);
        let wanted = folder.join("command");
        std::fs::create_dir_all(&wanted).expect("folder");
        command(&wanted, &modules, &[]);
        let ids: Vec<&str> = modules.iter().map(|module| module["id"].as_str().unwrap()).collect();
        for (at, order) in every_order(modules.len()).iter().enumerate() {
            let (inbox, found) = (folder.join(format!("inbox{at}")), folder.join(format!("found{at}")));
            let child = session(&inbox, &[]);
            for module in order {
                send(&inbox, &modules[*module], &found);
                std::thread::sleep(Duration::from_millis(30));
            }
            for id in &ids {
                assert_eq!(answer(&inbox, id)["status"], "done", "{id} {order:?}");
            }
            finish(&inbox, child);
            assert_same(&wanted, &found, &ids);
        }
    }
}

#[test]
fn a_failed_dependency_is_analysed_in_the_consumers_view() {
    let folder = work("failed");
    let modules = homes();
    let (wanted, found, inbox) = (folder.join("command"), folder.join("found"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    command(&wanted, &[modules[0].clone(), modules[2].clone()], &[]);
    let child = session(&inbox, &[]);
    let mut unwritable = placed(&modules[1], &found);
    unwritable["output"] = json!(folder);
    submit(&inbox, &unwritable);
    send(&inbox, &modules[0], &found);
    send(&inbox, &modules[2], &found);
    assert_eq!(answer(&inbox, "helper")["status"], "failed");
    assert_eq!(answer(&inbox, "caller")["status"], "done");
    assert_eq!(answer(&inbox, "store")["status"], "done");
    finish(&inbox, child);
    assert_same(&wanted, &found, &["caller", "store"]);
}

#[test]
fn a_dependency_that_never_arrives_is_given_up_when_the_session_is_told_to_finish() {
    let folder = work("missing");
    let modules = homes();
    let (wanted, found, inbox) = (folder.join("command"), folder.join("found"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    command(&wanted, &modules[..2], &[]);
    let child = session(&inbox, &[]);
    send(&inbox, &modules[0], &found);
    send(&inbox, &modules[1], &found);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!inbox.join("helper.answer.json").exists() && !inbox.join("caller.answer.json").exists());
    finish(&inbox, child);
    assert_eq!(answer(&inbox, "helper")["status"], "done");
    assert_eq!(answer(&inbox, "caller")["status"], "done");
    assert_same(&wanted, &found, &["caller", "helper"]);
}

#[test]
fn modules_that_need_each_other_are_still_answered() {
    let folder = work("cycle");
    let mut modules = homes();
    modules[2]["needs"] = json!(["caller"]);
    let (found, inbox) = (folder.join("found"), folder.join("inbox"));
    let child = session(&inbox, &[]);
    for module in &modules {
        send(&inbox, module, &found);
    }
    finish(&inbox, child);
    for id in ["caller", "helper", "store"] {
        assert_eq!(answer(&inbox, id)["status"], "done", "{id}");
    }
}

#[test]
fn the_consumer_view_switch_holds_in_a_session() {
    let folder = work("consumer");
    let modules = homes();
    let (wanted, found, inbox) = (folder.join("command"), folder.join("found"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    let switch = ["--debug", "effects-view=consumer"];
    command(&wanted, &modules, &switch);
    let child = session(&inbox, &switch);
    for module in &modules {
        send(&inbox, module, &found);
    }
    for id in &["caller", "helper", "store"] {
        assert_eq!(answer(&inbox, id)["status"], "done");
    }
    finish(&inbox, child);
    assert_same(&wanted, &found, &["caller", "helper", "store"]);
}

#[test]
fn a_tight_budget_drops_classes_and_writes_the_same() {
    let folder = work("tight");
    let modules = homes();
    let (wanted, found, inbox) = (folder.join("command"), folder.join("found"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    command(&wanted, &modules, &[]);
    let stats = folder.join("stats.jsonl");
    let switch = format!("build-stats={}", stats.display());
    let mut child = engine()
        .args(["--debug", &switch, "session", "--memory-budget-mb", "1", "--inbox"])
        .arg(&inbox)
        .spawn()
        .expect("session starts");
    waits(|| inbox.join("session.json").is_file(), "session.json");
    for at in [2, 1, 0] {
        send(&inbox, &modules[at], &found);
        answer(&inbox, modules[at]["id"].as_str().unwrap());
    }
    std::fs::write(inbox.join("finish"), "").expect("finish");
    assert!(child.wait().expect("ends").success());
    assert_same(&wanted, &found, &["caller", "helper", "store"]);
    let lines: Vec<Value> = std::fs::read_to_string(&stats)
        .expect("stats")
        .lines()
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    let last = lines.last().expect("session line");
    assert_eq!(last["store"]["effects"]["summariesKept"], 3, "{last}");
    assert!(last["evicted"].as_u64() > Some(0), "{lines:?}");
}

#[test]
fn an_unreadable_request_does_not_hold_its_consumers() {
    let folder = work("unreadable");
    let modules = homes();
    let (found, inbox) = (folder.join("found"), folder.join("inbox"));
    let child = session(&inbox, &[]);
    send(&inbox, &modules[0], &found);
    send(&inbox, &modules[2], &found);
    submit(&inbox, &json!({ "id": "helper" }));
    assert_eq!(answer(&inbox, "helper")["status"], "failed");
    assert_eq!(answer(&inbox, "caller")["status"], "done");
    finish(&inbox, child);
}

#[test]
fn a_module_sent_again_and_failing_leaves_nothing_behind() {
    let folder = work("again");
    let modules = homes();
    let (wanted, found, inbox) = (folder.join("command"), folder.join("found"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    command(&wanted, &modules[1..2], &[]);
    let child = session(&inbox, &[]);
    send(&inbox, &modules[2], &found);
    assert_eq!(answer(&inbox, "store")["status"], "done");
    std::fs::remove_file(inbox.join("store.answer.json")).expect("read");
    let mut unwritable = placed(&modules[2], &found);
    unwritable["output"] = json!(folder);
    submit(&inbox, &unwritable);
    assert_eq!(answer(&inbox, "store")["status"], "failed");
    send(&inbox, &modules[1], &found);
    finish(&inbox, child);
    assert_eq!(answer(&inbox, "helper")["status"], "done");
    assert_same(&wanted, &found, &["helper"]);
}

#[test]
fn an_entry_that_changes_between_requests_is_read_again() {
    let folder = work("changed");
    let copy = folder.join("classes");
    let (found, wanted, inbox) = (folder.join("found"), folder.join("command"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    let replace = |from: &str| {
        let _ = std::fs::remove_dir_all(&copy);
        let mut pending = vec![PathBuf::new()];
        while let Some(inside) = pending.pop() {
            std::fs::create_dir_all(copy.join(&inside)).expect("folder");
            for entry in std::fs::read_dir(Path::new(&classes(from)).join(&inside))
                .expect("classes")
                .flatten()
            {
                let name = inside.join(entry.file_name());
                if entry.path().is_dir() {
                    pending.push(name);
                } else {
                    std::fs::copy(entry.path(), copy.join(name)).expect("copied");
                }
            }
        }
    };
    let stubs = classes("stubs");
    let changing = module("changing", copy.to_str().expect("text"), &[&stubs], &[], &[]);
    let child = session(&inbox, &[]);
    replace("homes/client");
    send(&inbox, &changing, &found);
    assert_eq!(answer(&inbox, "changing")["status"], "done");
    std::fs::remove_file(inbox.join("changing.answer.json")).expect("read");
    replace("library");
    send(&inbox, &changing, &found);
    assert_eq!(answer(&inbox, "changing")["status"], "done");
    finish(&inbox, child);
    command(&wanted, std::slice::from_ref(&changing), &[]);
    assert_same(&wanted, &found, &["changing"]);
}

#[test]
fn a_module_rebuilt_in_place_is_read_again() {
    let folder = work("rebuilt");
    let package = folder.join("classes/lib");
    let (found, wanted, inbox) = (folder.join("found"), folder.join("command"), folder.join("inbox"));
    std::fs::create_dir_all(&wanted).expect("folder");
    std::fs::create_dir_all(&package).expect("folder");
    let compile = |whole: bool| {
        for entry in std::fs::read_dir(Path::new(&classes("library")).join("lib"))
            .expect("classes")
            .flatten()
        {
            let bytes = if whole {
                std::fs::read(entry.path()).expect("class")
            } else {
                Vec::new()
            };
            std::fs::write(package.join(entry.file_name()), bytes).expect("written");
        }
    };
    let stubs = classes("stubs");
    let main = folder.join("classes");
    let rebuilt = module("rebuilt", main.to_str().expect("text"), &[&stubs], &[], &[]);
    let child = session(&inbox, &[]);
    compile(false);
    send(&inbox, &rebuilt, &found);
    assert_eq!(answer(&inbox, "rebuilt")["status"], "done");
    std::fs::remove_file(inbox.join("rebuilt.answer.json")).expect("read");
    compile(true);
    send(&inbox, &rebuilt, &found);
    assert_eq!(answer(&inbox, "rebuilt")["status"], "done");
    finish(&inbox, child);
    command(&wanted, std::slice::from_ref(&rebuilt), &[]);
    assert_same(&wanted, &found, &["rebuilt"]);
}

#[test]
fn a_unit_that_waits_for_another_outlasts_the_idle_time() {
    let folder = work("patience");
    let modules = homes();
    let consumer = modules
        .iter()
        .find(|module| !module["needs"].as_array().expect("needs").is_empty())
        .expect("one");
    let inbox = folder.join("inbox");
    let mut command = engine();
    let mut child = command
        .args(["session", "--idle-seconds", "1", "--inbox"])
        .arg(&inbox)
        .spawn()
        .expect("starts");
    waits(|| inbox.join("session.json").is_file(), "session.json");
    let sent = Instant::now();
    send(&inbox, consumer, &folder.join("found"));
    let id = consumer["id"].as_str().expect("id");
    assert_eq!(answer(&inbox, id)["status"], "done");
    assert!(
        sent.elapsed() >= Duration::from_secs(5),
        "given up after {:?}",
        sent.elapsed()
    );
    assert!(child.wait().expect("ends").success());
}
