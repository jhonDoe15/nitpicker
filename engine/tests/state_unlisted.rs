mod state_support;

use serde_json::{Value, json};
use state_support::{Owners, owners};

fn closed_without(found: &Owners, owner: &str, field: &str, listed: usize) -> Option<String> {
    let open = &found.field(owner, field)["open"];
    let writes = found.writes(owner, field).len();
    (*open == Value::Null && writes < listed).then(|| format!("{owner}.{field} closed with {writes} writes"))
}

#[test]
fn a_java_write_the_lowering_does_not_follow_opens_the_field() {
    let found = owners(
        "java",
        "A.java",
        "class A {
           private int local, anon, nested, element[] = new int[1], constant;
           private java.util.List<Integer> list = new java.util.ArrayList<>();
           void a() { class Local { void g() { local = 5; list.add(1); } } }
           void b() { new Object() {{ anon = 7; }}; }
           interface H { static void bump(A a) { a.nested = 9; } }
           void c() { element[0] = 1; }
           enum E { ONE { void go(A a) { a.constant = 4; } } }
         }",
    );
    for field in ["local", "anon", "nested", "element", "constant", "list"] {
        assert_eq!(closed_without(&found, "A", field, 2), None);
    }
}

#[test]
fn a_typescript_write_the_lowering_does_not_follow_opens_the_field() {
    let found = owners(
        "typescript",
        "a.ts",
        "class A {
           private a = 0; private b = 0; private c = 0; private d = 0; private e = 0;
           private f: number[] = []; private g = { y: 0 }; private h = 0; private i?: number;
           run(x: any, o: A) {
             [this.a] = x; ({ k: this.b } = x); for (this.c of x) {}
             const self = this; self.d = 1; o.e = 2; this.f[0] = 1; this.g.y = 2;
             (this.h as number) = 3; delete this.i;
           }
         }",
    );
    for field in ["a", "b", "c", "d", "e", "f", "g", "h", "i"] {
        assert_eq!(closed_without(&found, "A", field, 2), None);
    }
}

#[test]
fn a_rust_write_the_lowering_does_not_follow_opens_the_field() {
    let found = owners(
        "rust",
        "a.rs",
        "struct S { a: u8, b: u8, d: [u8; 1], e: u8, g: u8, h: u8, j: u8, k: u8, m: u8 }
         impl S {
           fn new() -> S { S { a: 0, b: 0, d: [0], e: 0, g: 0, h: 0, j: 0, k: 0, m: 0 } }
           fn run(&mut self) {
             (self.a, self.b) = (1, 2); self.d[0] = 1;
             let Self { e, .. } = self; *e = 3;
           }
           fn more(&mut self) {
             match self { S { g, .. } => *g = 1 }
             let S { ref mut h, .. } = *self;
             addr_of_mut!(self.j);
             log_it!{{ self.k += 1; }}
           }
         }
         fn boxed(s: &mut Box<S>) { s.m = 7; }",
    );
    for field in ["a", "b", "d", "e", "g", "h", "j", "k", "m"] {
        assert_eq!(closed_without(&found, "S", field, 2), None);
    }
}

#[test]
fn a_check_does_not_outlive_a_change_to_what_it_reads() {
    let found = owners(
        "java",
        "A.java",
        "class A {
           private boolean busy; private boolean started; private int a; private boolean seen;
           void reset() { busy = true; }
           void go() { if (!busy) { reset(); started = true; } }
           void sum(int b) { if (a + b == 0) { a = 5; seen = true; } }
         }",
    );
    assert_eq!(found.writes("A", "started")[0]["checks"], json!([]));
    assert_eq!(found.writes("A", "seen")[0]["checks"], json!([]));
}

#[test]
fn skipped_and_wrapped_statements_keep_every_combination() {
    let found = owners(
        "java",
        "A.java",
        "class A {
           private boolean loading; private boolean failed;
           void end(boolean ok, Object lock) {
             synchronized (lock) { if (ok) { loading = true; failed = false; return; } loading = false; failed = true; }
           }
           void maybe(boolean ok) { boolean r = ok || (failed = true); loading = true; }
         }",
    );
    assert_eq!(
        found.groups("A", "end"),
        ["return: loading=false failed=true", "return: loading=true failed=false"]
    );
    assert_eq!(
        found.groups("A", "maybe"),
        ["return: failed=true loading=true", "return: loading=true"]
    );
}

#[test]
fn an_uncaught_exception_still_leaves_the_writes_behind() {
    let found = owners(
        "java",
        "A.java",
        "class A {
           private int state;
           void run() { try { state = 1; work(); state = 0; } catch (java.io.IOException e) { state = 2; } }
         }",
    );
    assert!(found.groups("A", "run").contains(&"throw: state=literal".to_string()));
}
