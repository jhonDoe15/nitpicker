use super::RepeatedKeyedScan;
use crate::rust::rules::per_item::tests::{messages, run};

const LIB: &str = "mod users;\nmod report;\n";
const USERS: &str = "pub struct User { pub id: u64, pub email: String }
pub struct Users { all: Vec<User>, roles: [User; 3] }
impl Users {
    pub fn by_id(&self, id: u64) -> Option<&User> {
        self.all.iter().find(|user| user.id == id)
    }
    pub fn role(&self, id: u64) -> Option<&User> {
        self.roles.iter().find(|user| user.id == id)
    }
    pub fn drop(&mut self, id: u64) {
        if let Some(at) = self.all.iter().position(|user| user.id == id) { self.all.remove(at); }
    }
}
pub fn seen(users: &mut Vec<User>, id: u64) {
    if !users.iter().any(|user| user.id == id) { users.push(User::of(id)); }
}
pub fn linked(users: &[User], id: u64) -> usize {
    users.iter().filter(|user| user.id == id || user.boss == id).count()
}
pub fn covers(users: &[User], id: u64) -> bool {
    users.iter().any(|user| { if user.all { return true; } user.id == id })
}
pub fn under(users: &[User], id: u64, path: &str) -> bool {
    users.iter().any(|user| user.path.starts_with(path) && user.id == id)
}
pub fn at(users: &[User], id: usize) -> Option<&User> {
    users.get(id).filter(|user| user.id == id).or_else(|| users.iter().find(|user| user.id == id))
}
pub fn user(users: &[User], id: u64) -> Option<&User> {
    users.iter().find(|user| user.id == id)
}
";

fn found(name: &str, text: &str) -> Vec<(String, usize)> {
    let text = format!("use crate::users::{{User, Users, at, covers, linked, seen, under, user}};\n{text}");
    let sources = [
        ("src/lib.rs", LIB),
        ("src/users.rs", USERS),
        ("src/report.rs", text.as_str()),
    ];
    run(&RepeatedKeyedScan::default(), name, "", &sources)
}

fn in_users(line: usize) -> Vec<(String, usize)> {
    vec![("users.rs".to_string(), line)]
}

#[test]
fn a_method_that_searches_its_own_list_for_every_element_is_reported() {
    let looped = "pub fn mails(users: &Users, ids: &[u64]) { for id in ids { send(users.by_id(*id)); } }";
    assert_eq!(found("scan-loop", looped), in_users(5));
    let mapped =
        "pub fn mails(users: &Users, ids: &[u64]) -> usize { ids.iter().filter_map(|id| users.by_id(*id)).count() }";
    assert_eq!(found("scan-map", mapped), in_users(5));
    let held = "pub struct App { users: std::sync::Arc<Users> }
impl App { fn mails(&self, ids: &[u64]) { for id in ids { send(self.users.by_id(*id)); } } }";
    assert_eq!(found("scan-held", held), in_users(5));
    let handed = "pub fn mails(users: &Users, all: &[u64]) {
let any = |ids: &[u64]| ids.iter().find_map(|id| users.by_id(*id)); any(&[1, 2]); any(all); }";
    assert_eq!(found("scan-handed", handed), in_users(5));
}

#[test]
fn a_function_that_searches_a_list_it_is_given_is_reported() {
    let given = "pub fn mails(all: &[User], ids: &[u64]) { for id in ids { send(user(all, *id)); } }";
    assert_eq!(found("scan-given", given), in_users(30));
}

#[test]
fn a_search_that_is_not_repeated_over_the_same_list_is_left() {
    let left = [
        ("once", "pub fn mail(users: &Users, id: u64) { send(users.by_id(id)); }"),
        (
            "same",
            "pub fn mails(users: &Users, id: u64, all: &[u64]) { for _ in all { send(users.by_id(id)); } }",
        ),
        (
            "maybe",
            "pub fn mail(users: &Users, id: Option<u64>) { id.map(|id| send(users.by_id(id))); }",
        ),
        (
            "few",
            "pub fn mails(users: &Users) { for id in [1, 2] { send(users.by_id(id)); } }",
        ),
        (
            "named",
            "pub fn mails(users: &Users) { let any = |ids: &[u64]| ids.iter().find_map(|id| users.by_id(*id));
            any(&[1, 2]); any(&[3]); }",
        ),
        (
            "under",
            "pub fn mails(all: &[User], ids: &[u64]) { for id in ids { send(under(all, *id, \"a\")); } }",
        ),
        (
            "at",
            "pub fn mails(all: &[User], ids: &[usize]) { for id in ids { send(at(all, *id)); } }",
        ),
        (
            "lent",
            "pub fn mails(all: &mut Vec<User>, ids: &[u64]) {
            for id in ids { if user(all, *id).is_none() { put(all, *id); } } }",
        ),
        (
            "removed",
            "pub fn mails(users: &mut Users, ids: &[u64]) { for id in ids { users.drop(*id); } }",
        ),
        (
            "array",
            "pub fn mails(users: &Users, ids: &[u64]) { for id in ids { send(users.role(*id)); } }",
        ),
        (
            "each",
            "pub fn mails(teams: &[Team]) { for team in teams { send(user(&team.users, team.lead)); } }",
        ),
        (
            "fresh",
            "pub fn mails(ids: &[u64]) { for id in ids { let all: Users = load(id); send(all.by_id(*id)); } }",
        ),
        (
            "grown",
            "pub fn mails(ids: &[u64]) { let mut all = vec![]; for id in ids { seen(&mut all, *id); } }",
        ),
        (
            "covers",
            "pub fn mails(all: &[User], ids: &[u64]) { for id in ids { send(covers(all, *id)); } }",
        ),
        (
            "placed",
            "pub fn mails(all: &mut Vec<User>, ids: &[u64]) {
            for id in ids { user(all, *id); all[0] = next(); } }",
        ),
        (
            "either",
            "pub fn mails(all: &[User], ids: &[u64]) { for id in ids { send(linked(all, *id)); } }",
        ),
        (
            "changed",
            "pub fn mails(all: &mut Vec<User>, ids: &[u64]) {
            for id in ids { user(all, *id); all.swap(0, 1); } }",
        ),
        (
            "walked",
            "pub fn last(all: &[User], ids: &[u64]) { let mut below = all;
            for id in ids { below = user(below, *id).map_or(below, |one| &one.team); } }",
        ),
        (
            "unknown",
            "pub fn mails(ids: &[u64]) { let users = load(); for id in ids { send(users.by_id(*id)); } }",
        ),
    ];
    for (name, text) in left {
        assert!(found(&format!("scan-{name}"), text).is_empty(), "{name}");
    }
}

#[test]
fn the_message_names_the_list_and_the_call() {
    let text = "use crate::users::Users;\npub fn mails(users: &Users, ids: &[u64]) { for id in ids { \
        send(users.by_id(*id)); } }";
    let sources = [("src/lib.rs", LIB), ("src/users.rs", USERS), ("src/report.rs", text)];
    let found = messages(&RepeatedKeyedScan::default(), "scan-message", "", &sources);
    let start = "`self.all` is scanned by a key on every call, and `users.by_id` calls it for every element of `ids` (";
    assert!(found[0].starts_with(start), "{}", found[0]);
    let chained = text.replace("users.by_id(*id)", "users.clone().by_id(*id)");
    let sources = [
        ("src/lib.rs", LIB),
        ("src/users.rs", USERS),
        ("src/report.rs", chained.as_str()),
    ];
    let found = messages(&RepeatedKeyedScan::default(), "scan-chained", "", &sources);
    assert!(
        found[0].contains("and `by_id` calls it for every element of `ids`"),
        "{}",
        found[0]
    );
}
