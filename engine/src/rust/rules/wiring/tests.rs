use super::BypassedCollaborator;
use crate::rust::rules::lines;

const SERVICE: &str = "
use chrono::{DateTime, Utc};
use reqwest::Client;

pub struct Service<T = Wall> {
    time: T,
    client: Client,
}

impl<T> Service<T>
where
    T: Generator<DateTime<Utc>>,
{
    pub fn new(client: Client, time: T) -> Self {
        Service { time, client }
    }

    pub fn created(&self) -> DateTime<Utc> {
        Utc::now()
    }

    pub fn fetch(&self) {
        let other = Client::new();
    }

    pub fn expires(&self) -> DateTime<Utc> {
        Utc::now() + Duration::hours(1)
    }

    fn unrelated() -> DateTime<Utc> {
        Utc::now()
    }
}
";

#[test]
fn a_given_clock_and_client_are_not_bypassed() {
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", SERVICE), vec![19, 23, 27]);
}

#[test]
fn a_dyn_clock_is_given() {
    let text = "pub struct A { clock: Arc<dyn Clock> }\nimpl A {\n    fn at(&self) -> SystemTime {\n        SystemTime::now()\n    }\n}\n";
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", text), vec![4]);
}

#[test]
fn timing_optional_and_self_built_collaborators_are_left_alone() {
    let timed = "pub struct A { clock: Arc<dyn Clock> }\nimpl A {\n    fn took(&self) -> u64 {\n        let start = SystemTime::now();\n        work();\n        start.elapsed()\n    }\n    fn age(&self, from: DateTime<Utc>) -> TimeDelta {\n        Utc::now() - from\n    }\n}\n";
    let own = "pub struct A { client: reqwest::Client }\nimpl A {\n    fn new() -> Self {\n        A { client: reqwest::Client::new() }\n    }\n    fn get(&self) {\n        reqwest::get(\"a\");\n    }\n}\n";
    let optional = "pub struct A { clock: Option<Arc<dyn Clock>> }\nimpl A {\n    fn at(&self) -> SystemTime {\n        SystemTime::now()\n    }\n}\n";
    for text in [timed, own, optional] {
        assert_eq!(lines(&BypassedCollaborator, "src/a.rs", text), Vec::<usize>::new(), "{text}");
    }
}

#[test]
fn a_cutoff_by_a_declared_length_of_time_is_not_timing() {
    let text = "pub struct A { clock: Arc<dyn Clock>, ttl: Duration }\nimpl A {\n    fn cleanup(&self) {\n        let now = Utc::now();\n        self.remove(now - self.ttl);\n    }\n}\n";
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", text), vec![4]);
}

#[test]
fn test_code_is_left_alone() {
    let text = format!("#[cfg(test)]\nmod tests {{\n{SERVICE}}}\n");
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", &text), Vec::<usize>::new());
}
