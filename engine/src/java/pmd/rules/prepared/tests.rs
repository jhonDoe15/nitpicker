use super::super::XPathRules;
use crate::engine::request::Request;
use std::sync::Arc;

fn request(name: &str, text: &str, only: Option<&str>) -> Request {
    let path = std::env::temp_dir().join(format!("np-prepared-{}-{name}", std::process::id()));
    std::fs::write(&path, text).expect("rule file");
    let request = Request::default().with("--xpath-rules", &path.display().to_string());
    only.map_or(request.clone(), |only| request.with("--xpath-only", only))
}

/// A list of its own for each test: the kept sets are shared by the process.
fn two(first: &str) -> String {
    format!(r#"[{{"name":"{first}","xpath":"//ClassBody"}},{{"name":"PreparedB","xpath":"//Block"}}]"#)
}

fn rules(name: &str, text: &str, only: Option<&str>) -> XPathRules {
    XPathRules::from_env(&request(name, text, only)).expect("rules")
}

#[test]
fn the_requests_of_two_modules_with_the_same_rules_prepare_and_copy_them_once() {
    let list = two("PreparedOnce");
    let (first, second) = (rules("first.json", &list, None), rules("second.json", &list, None));
    assert!(Arc::ptr_eq(&first.prepared, &second.prepared));
    let copy_of = |rules: &XPathRules| {
        std::thread::scope(|scope| scope.spawn(|| rules.copies().as_ptr() as usize).join().expect("copy"))
    };
    assert_eq!(
        copy_of(&first),
        copy_of(&second),
        "the next request's thread takes over the copy of the one that ended"
    );
}

#[test]
fn two_threads_at_work_never_share_a_copy() {
    let rules = rules("shared.json", &two("PreparedApart"), None);
    let (here, there) = (
        rules.copies(),
        std::thread::scope(|scope| scope.spawn(|| rules.copies().as_ptr() as usize).join().expect("copy")),
    );
    assert_ne!(here.as_ptr() as usize, there);
}

#[test]
fn another_selection_or_list_gets_rules_of_its_own() {
    let list = &two("PreparedA");
    let names = |rules: &XPathRules| rules.copies().iter().map(|rule| rule.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&rules("all.json", list, None)), ["PreparedA", "PreparedB"]);
    assert_eq!(names(&rules("all.json", list, Some("PreparedB"))), ["PreparedB"]);
    assert_eq!(
        names(&rules("all.json", &list.replace("PreparedB", "PreparedC"), None)),
        ["PreparedA", "PreparedC"]
    );
    assert_eq!(names(&rules("all.json", list, None)), ["PreparedA", "PreparedB"]);
}

#[test]
fn a_request_without_a_list_never_lends_its_empty_rules_to_one_with_a_list() {
    let request = request("none.json", &two("PreparedAfterNone"), None);
    let (none, another) = (XPathRules::none(&request), XPathRules::none(&request));
    assert_ne!(none.prepared.id, another.prepared.id);
    assert!(none.copies().is_empty());
    assert_eq!(XPathRules::from_env(&request).expect("rules").copies().len(), 2);
}

#[test]
fn idle_copies_never_outnumber_the_cores() {
    let rules = rules("idle.json", &two("PreparedIdle"), None);
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let lent: Vec<_> = (0..cores + 3).map(|_| rules.prepared.lend()).collect();
    drop(lent);
    assert_eq!(rules.prepared.idle.lock().expect("idle").len(), cores);
}
