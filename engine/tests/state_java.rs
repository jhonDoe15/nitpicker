mod state_support;

use serde_json::json;
use state_support::{Owners, owners};

fn java(source: &str) -> Owners {
    owners("java", "A.java", source)
}

#[test]
fn a_field_is_open_when_an_unlisted_write_may_exist() {
    let found = java(
        "class A {
           int visible;
           @Value private String bound;
           @Nullable private String inert;
           private int silent;
           private int far;
           A() { inert = null; }
           void reach(Object other) { var x = make(); x.far = 1; }
         }
         class B implements java.io.Serializable {
           private int kept; private transient int skipped; void s() { kept = 1; skipped = 1; }
         }
         @Entity class C { private int row; void s() { row = 1; } }",
    );
    for (field, open) in [
        ("visible", "visible"),
        ("bound", "annotated"),
        ("far", "unknown-receiver"),
    ] {
        assert_eq!(found.field("A", field)["open"], open, "{field}");
    }
    assert_eq!(found.field("A", "silent")["open"], "never-written");
    assert_eq!(found.field("A", "inert")["open"], json!(null));
    assert_eq!(found.field("B", "kept")["open"], "serialized");
    assert_eq!(found.field("B", "skipped")["open"], json!(null));
    assert_eq!(found.field("C", "row")["open"], "annotated");
}

#[test]
fn flags_set_in_opposite_branches_are_never_one_group() {
    let found = java(
        "class A {
           private boolean loading; private boolean failed;
           void end(boolean ok) {
             if (ok) { loading = true; failed = false; } else { loading = false; failed = true; }
           }
         }",
    );
    assert_eq!(
        found.groups("A", "end"),
        ["return: loading=false failed=true", "return: loading=true failed=false"]
    );
}

#[test]
fn a_call_that_may_throw_shows_the_writes_made_so_far() {
    let found = java(
        "class A {
           private boolean busy; private final java.util.List<String> items = new java.util.ArrayList<>();
           void run() { busy = true; fetch(); busy = false; }
           void safe() { busy = true; items.size(); busy = false; }
           void guarded() { busy = true; try { fetch(); } finally { busy = false; } }
         }",
    );
    assert_eq!(
        found.groups("A", "run"),
        ["call: busy=true", "return: busy=false", "throw: busy=true"]
    );
    assert_eq!(found.groups("A", "safe"), ["return: busy=false"]);
    assert_eq!(
        found.groups("A", "guarded"),
        ["call: busy=true", "return: busy=false", "throw: busy=false"]
    );
}

#[test]
fn a_value_says_what_it_reads() {
    let found = java(
        "class A {
           private java.util.List<String> items; private int count; private boolean empty; private Status status;
           void select(java.util.List<String> next) {
             items = java.util.List.copyOf(next); count = next.size(); empty = next.isEmpty(); status = Status.PAID;
           }
           void moved(int n) { n = n + 1; count = n; }
         }",
    );
    let value = |field: &str| found.writes("A", field)[0]["value"].clone();
    let next = json!({"origin": "name", "name": "next"});
    assert_eq!(
        value("count"),
        json!({"class": "derived", "from": next, "how": {"as": "length"}})
    );
    assert_eq!(
        value("empty"),
        json!({"class": "derived", "from": next, "how": {"as": "empty"}})
    );
    assert_eq!(value("status"), json!({"class": "constant", "text": "Status.PAID"}));
    assert_eq!(found.writes("A", "count")[1]["value"], json!({"class": "opaque"}));
}

#[test]
fn a_check_counts_before_or_after_the_write() {
    let found = java(
        "class A {
           private int size; private Status status;
           A(int size) { this.size = size; if (size <= 0) throw new IllegalStateException(); }
           void setSize(int size) { this.size = size; }
           void pay() { if (status != Status.PENDING) throw new IllegalStateException(); status = Status.PAID; }
         }",
    );
    let name = |text: &str| {
        let from = json!({"origin": "name", "name": text});
        json!({"class": "derived", "from": from, "how": {"as": "same"}})
    };
    let zero = json!({"class": "literal", "text": "0"});
    let sizes = found.writes("A", "size");
    assert_eq!(
        sizes[0]["later_checks"],
        json!([{"subject": name("size"), "operator": ">", "other": zero}])
    );
    assert_eq!(sizes[1]["later_checks"], json!([]));
    assert_eq!(sizes[1]["checks"], json!([]));
    let paid = &found.writes("A", "status")[0]["checks"][0];
    assert_eq!(paid["operator"], "==");
    assert_eq!(paid["other"], json!({"class": "constant", "text": "Status.PENDING"}));
}

#[test]
fn a_change_in_place_is_a_write_and_an_escaping_value_is_shared() {
    let found = java(
        "class A {
           private final java.util.Set<String> used = new java.util.HashSet<>();
           private java.util.List<String> kept = java.util.List.of();
           private String label = \"\";
           String get(String key) { used.add(key); return label; }
           java.util.List<String> kept() { return kept; }
         }",
    );
    assert_eq!(
        found.writes("A", "used")[1]["value"],
        json!({"class": "changed", "by": "add"})
    );
    assert_eq!(found.field("A", "used")["shared"], false);
    assert_eq!(found.field("A", "kept")["shared"], true);
    assert_eq!(found.field("A", "label")["shared"], false);
}

#[test]
fn writes_that_run_later_or_in_nested_types_are_their_own_methods() {
    let found = java(
        "class A {
           private boolean done; private A peer;
           void start() { register(() -> done = true); }
           class Inner { void stop() { done = false; } }
           void shadow(boolean done) { done = true; }
           void other(A that) { that.done = true; }
           int helper() { return done ? 1 : 0; }
         }",
    );
    assert_eq!(found.method("A", "start$lambda@3")["deferred"], true);
    assert_eq!(found.method("A", "Inner.stop")["deferred"], true);
    assert_eq!(found.method("A", "shadow")["groups"], json!([]));
    let others: Vec<_> = found
        .writes("A", "done")
        .iter()
        .map(|write| write["other_instance"].clone())
        .collect();
    assert!(others.contains(&json!(true)));
    assert_eq!(
        found.method("A", "helper")["reads"],
        json!([{"field": "done", "before_write": true}])
    );
}

#[test]
fn a_method_lists_its_own_calls_and_whether_it_only_throws() {
    let found = java(
        "class A extends Base {
           private int seen;
           Object get(String key) { seen++; return super.get(key); }
           void refuse() { throw new UnsupportedOperationException(); }
         }",
    );
    assert_eq!(found.owner("A")["extends"], "Base");
    assert_eq!(found.method("A", "get")["calls"], json!(["super.get/1"]));
    assert_eq!(found.method("A", "get")["parameters"], 1);
    assert_eq!(found.method("A", "refuse")["always_throws"], true);
}

#[test]
fn a_write_from_a_sibling_type_in_the_same_file_is_listed() {
    let found = java(
        "class A {
           static class Held { private int count; }
           static class Other {
             void bump(Held held) { held.count = 1; }
             void cast(Object held) { ((A.Held) held).count = 2; }
           }
         }",
    );
    assert_eq!(found.writes("Held", "count").len(), 2);
    assert_eq!(found.field("Held", "count")["open"], json!(null));
    assert_eq!(found.method("Held", "Other.bump")["deferred"], true);
}

#[test]
fn only_the_jdk_type_of_that_name_is_immutable() {
    let found = java(
        "import java.time.Instant;
         import java.math.*;
         import other.UUID;
         class Duration { public int n; }
         class A {
           private Duration own; private UUID foreign; private LocalDate unimported;
           private Instant imported; private BigDecimal onDemand; private java.time.Duration qualified; private String text;
           Duration own() { return own; } UUID foreign() { return foreign; } LocalDate unimported() { return unimported; }
           Instant imported() { return imported; } BigDecimal onDemand() { return onDemand; }
           java.time.Duration qualified() { return qualified; } String text() { return text; }
         }",
    );
    for (field, shared) in [("own", true), ("foreign", true), ("unimported", true)] {
        assert_eq!(found.field("A", field)["shared"], shared, "{field}");
    }
    for field in ["imported", "onDemand", "qualified", "text"] {
        assert_eq!(found.field("A", field)["shared"], false, "{field}");
    }
}
