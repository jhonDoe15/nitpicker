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
        assert_eq!(
            lines(&BypassedCollaborator, "src/a.rs", text),
            Vec::<usize>::new(),
            "{text}"
        );
    }
}

#[test]
fn a_cutoff_by_a_declared_length_of_time_is_not_timing() {
    let text = "pub struct A { clock: Arc<dyn Clock>, ttl: Duration }\nimpl A {\n    fn cleanup(&self) {\n        let now = Utc::now();\n        self.remove(now - self.ttl);\n    }\n}\n";
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", text), vec![4]);
}

#[test]
fn look_alikes_are_left_alone() {
    let other_client = "use reqwest::Client as Http;\nuse aws_sdk_s3::Client;\npub struct A { raw: reqwest::Client }\nimpl A {\n    fn new(raw: reqwest::Client) -> Self {\n        A { raw }\n    }\n    fn s3(&self) {\n        Client::new();\n    }\n    fn renew(&mut self) {\n        self.raw = reqwest::Client::new();\n    }\n}\n";
    let other_module = "mod a {\n    pub struct S { clock: Arc<dyn Clock> }\n    impl S {}\n}\nmod b {\n    pub struct S;\n    impl S {\n        fn at(&self) {\n            Utc::now();\n        }\n    }\n}\n";
    let ticks = "pub struct A<C: LogicalClock> { clock: C }\nimpl<C> A<C> {\n    fn at(&self) {\n        SystemTime::now();\n    }\n}\n";
    let monotonic = "use governor::clock::Clock;\npub struct A<C: Clock> { clock: C }\nimpl<C> A<C> {\n    fn at(&self) {\n        Utc::now();\n    }\n}\n";
    let kept = "pub struct A { clock: Arc<dyn Clock>, started: SystemTime }\nimpl A {\n    fn begin(&mut self) {\n        self.started = SystemTime::now();\n    }\n    fn took(&self) {\n        self.started.elapsed();\n    }\n}\n";
    let millis = "pub struct A { clock: Arc<dyn Clock> }\nimpl A {\n    fn took(&self) {\n        let start = Utc::now().timestamp_millis();\n        let end = Utc::now().timestamp_millis();\n        record(end - start);\n    }\n}\n";
    let nested = "pub struct A { clock: Arc<dyn Clock> }\nimpl A {\n    fn run(&self) {\n        fn stamp() {\n            Utc::now();\n        }\n    }\n}\n";
    for text in [other_client, other_module, ticks, monotonic, kept, millis, nested] {
        assert_eq!(
            lines(&BypassedCollaborator, "src/a.rs", text),
            Vec::<usize>::new(),
            "{text}"
        );
    }
}

#[test]
fn a_borrowed_clock_counts_and_a_unix_timestamp_is_not_timing() {
    let text = "pub struct A<'a> { clock: &'a dyn Clock }\nimpl A<'_> {\n    fn at(&self) {\n        SystemTime::now().duration_since(UNIX_EPOCH);\n    }\n}\n";
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", text), vec![4]);
}

#[test]
fn test_code_is_left_alone() {
    let text = format!("#[cfg(test)]\nmod tests {{\n{SERVICE}}}\n");
    assert_eq!(lines(&BypassedCollaborator, "src/a.rs", &text), Vec::<usize>::new());
}
