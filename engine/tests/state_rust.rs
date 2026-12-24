mod state_support;

use serde_json::json;
use state_support::{Owners, owners};

fn rust(source: &str) -> Owners {
    owners("rust", "a.rs", source)
}

#[test]
fn a_field_is_open_when_an_unlisted_write_may_exist() {
    let found = rust(
        "pub struct A { pub shown: u8, kept: u8, lent: u8, far: u8 }
         impl A {
           fn new() -> Self { Self { shown: 0, kept: 0, lent: 0, far: 0 } }
           fn lend(&mut self) { change(&mut self.lent); }
         }
         fn reach() { let mut x = make(); x.far = 1; }
         #[derive(serde::Deserialize)] struct B { value: u8 }",
    );
    assert_eq!(found.field("A", "shown")["open"], "visible");
    assert_eq!(found.field("A", "kept")["open"], json!(null));
    assert_eq!(found.field("A", "lent")["open"], "borrowed");
    assert_eq!(found.field("A", "far")["open"], "unknown-receiver");
    assert_eq!(found.field("B", "value")["open"], "serialized");
}

#[test]
fn an_error_return_is_a_failure_and_its_check_is_kept() {
    let found = rust(
        "struct Percent { value: u8 }
         impl Percent {
           fn new(value: u8) -> Result<Self, E> {
             if value > 100 { return Err(E); }
             Ok(Self { value })
           }
           fn set(&mut self, value: u8) { self.value = value; }
         }",
    );
    let writes = found.writes("Percent", "value");
    assert_eq!(writes[0]["checks"][0]["operator"], "<=");
    assert_eq!(writes[1]["checks"], json!([]));
    assert_eq!(found.method("Percent", "new")["construction"], true);
}

#[test]
fn flags_options_and_collections_change_as_writes() {
    let found = rust(
        "struct A { busy: bool, last: Option<u8>, seen: Vec<u8> }
         impl A {
           async fn run(&mut self) -> Result<(), E> { self.busy = true; work().await?; self.busy = false; Ok(()) }
           fn forget(&mut self) { self.last.take(); self.seen.push(1); }
           fn pick(&mut self, k: Kind) { for _ in 0..2 { match k { Kind::Stop => break, _ => self.busy = true } } }
         }",
    );
    let groups = found.groups("A", "run");
    assert_eq!(groups, ["return: busy=false", "suspend: busy=true"]);
    assert_eq!(found.groups("A", "forget"), ["return: last=null seen=changed"]);
    assert_eq!(found.groups("A", "pick"), ["return: busy=true"]);
}

#[test]
fn a_write_after_a_match_with_an_empty_arm_is_listed() {
    let found = rust(
        "struct A { done: u8 }
         impl A {
           fn set(&mut self, v: &str) {
             match v { \"none\" => { return; } _ => {} }
             self.done = 1;
           }
         }",
    );
    assert_eq!(found.writes("A", "done").len(), 1);
}
