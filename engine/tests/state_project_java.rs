mod state_support;

use serde_json::json;
use state_support::{Owners, project};

fn java(files: &[(&str, &str)], flags: &[&str]) -> Owners {
    project("java", files, flags)
}

const ACCOUNT: &str = "package p;
import java.util.List;
public class Account {
    int balance;
    List<String> notes;
    String name;
    public int shown = 1;
}";

#[test]
fn a_write_from_another_file_is_listed_with_its_checks() {
    let other = "package p;
class Bank {
    void take(Account account, int amount) {
        if (amount > 0) account.balance = amount;
        account.notes.add(\"taken\");
        account.name = \"x\";
    }
}";
    let found = java(&[("Account.java", ACCOUNT), ("Bank.java", other)], &[]);
    let balance = found.writes("Account", "balance");
    assert_eq!(balance.len(), 1);
    assert_eq!(balance[0]["other_instance"], json!(true));
    assert_eq!(balance[0]["checks"][0]["operator"], json!(">"));
    let method = found.method("Account", "Bank.take");
    assert_eq!(method["file"], json!("Bank.java"));
    assert_eq!(method["construction"], json!(false));
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
    assert_eq!(found.writes("Account", "notes")[0]["value"]["class"], json!("changed"));
}

#[test]
fn an_inherited_field_written_without_a_receiver_is_listed() {
    let child = "package p;
class Child extends Account {
    Child() { balance = 1; }
    void reset() { this.name = null; }
}";
    let found = java(&[("Account.java", ACCOUNT), ("Child.java", child)], &[]);
    assert_eq!(found.writes("Account", "balance")[0]["other_instance"], json!(false));
    assert_eq!(found.writes("Account", "name").len(), 1);
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
}

#[test]
fn a_same_named_field_of_another_type_is_not_a_write() {
    let other = "package p;
class Other {
    int balance;
    void set(Other other) { other.balance = 2; balance = 3; }
}";
    let found = java(&[("Account.java", ACCOUNT), ("Other.java", other)], &[]);
    assert!(found.writes("Account", "balance").is_empty());
    assert_eq!(found.field("Account", "balance")["open"], json!("never-written"));
}

#[test]
fn a_receiver_that_does_not_resolve_opens_the_field() {
    let other = "package p;
class Bank {
    void take() { Missing.current().balance = 2; }
    Object read() { return Missing.current().notes; }
}";
    let found = java(&[("Account.java", ACCOUNT), ("Bank.java", other)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("unknown-receiver"));
    assert_eq!(found.field("Account", "notes")["shared"], json!(true));
    assert_eq!(found.field("Account", "name")["open"], json!("never-written"));
}

#[test]
fn a_write_the_lowering_does_not_reach_opens_the_field() {
    let other = "package p;
class Bank {
    int taken = Bank.first().balance++;
    static Account first() { return new Account(); }
}";
    let found = java(&[("Account.java", ACCOUNT), ("Bank.java", other)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("unrecognised"));
}

#[test]
fn names_outside_java_sources_and_published_types_stay_open() {
    let strings = "class Names { String field = \"balance\"; }";
    let files = [
        ("Account.java", ACCOUNT),
        ("Names.java", strings),
        ("View.kt", "account.name = 1"),
    ];
    let found = java(&files, &["--other=View.kt", "--published=Account.java"]);
    assert_eq!(found.field("Account", "name")["open"], json!("visible"));
    assert_eq!(found.field("Account", "shown")["open"], json!("visible"));
    assert_eq!(found.field("Account", "balance")["open"], json!("reflective"));
}

#[test]
fn a_type_a_framework_fills_is_open() {
    let controller = "package p;
import org.springframework.web.bind.annotation.PostMapping;
class Accounts {
    @PostMapping void save(Account account) {}
}";
    let found = java(&[("Account.java", ACCOUNT), ("Accounts.java", controller)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("serialized"));
}

#[test]
fn a_write_to_a_class_of_the_same_name_stays_with_its_owner() {
    let near = "package p;
class Outer {
    static class Account { int balance; }
    void take(Account mine, p.Account theirs) {
        mine.balance = 1;
        ((Account) mine).balance = 2;
        theirs.balance = 3;
    }
}";
    let found = java(&[("Account.java", ACCOUNT), ("Outer.java", near)], &[]);
    let lines: Vec<u64> = found
        .writes("Account", "balance")
        .iter()
        .map(|write| write["line"].as_u64().expect("line"))
        .collect();
    assert_eq!(lines, [7]);
}

#[test]
fn a_private_field_is_not_opened_by_an_unresolved_receiver_elsewhere() {
    let own = "package p; class Own { private int total; void add() { total = 1; } }";
    let far = "package p; class Far { void take() { Missing.current().total = 2; } }";
    let found = java(&[("Own.java", own), ("Far.java", far)], &[]);
    assert_eq!(found.field("Own", "total")["open"], json!(null));
}

#[test]
fn a_private_field_of_a_class_named_beside_reflection_is_open() {
    let own = "package p; public class Own { private int total; void add() { total = 1; } }";
    let far = "package p; class Far { Object f() throws Exception { return Own.class.getDeclaredField(\"total\"); } }";
    let found = java(&[("Own.java", own), ("Far.java", far)], &[]);
    assert_eq!(found.field("Own", "total")["open"], json!("reflective"));
}

#[test]
fn a_value_that_leaves_through_any_expression_is_shared() {
    let other = "package p;
class Bank {
    Object a(Account x) { return switch (x.shown) { case 1 -> x.notes; default -> null; }; }
    void b(Account x) { if (x.kept instanceof java.util.ArrayList<String> list) list.clear(); }
    void c(Account x) { java.util.function.Consumer<String> add = x.added::add; }
}";
    let account = "package p;
import java.util.List;
public class Account { int shown; List<String> notes; List<String> kept; List<String> added; }";
    let found = java(&[("Account.java", account), ("Bank.java", other)], &[]);
    for field in ["notes", "kept", "added"] {
        assert_eq!(found.field("Account", field)["shared"], json!(true), "{field}");
    }
}

#[test]
fn a_statically_imported_write_opens_the_field() {
    let holder = "package p; public class Holder { public static int count; }";
    let other = "package q; import static p.Holder.count; class Bank { void f() { count = 1; } }";
    let found = java(&[("Holder.java", holder), ("Bank.java", other)], &[]);
    assert_eq!(found.field("Holder", "count")["open"], json!("unknown-receiver"));
}

#[test]
fn a_type_a_binding_library_can_fill_is_open_with_the_types_it_holds() {
    let order = "package p; public class Order { int total; Line line; }";
    let line = "package p; public class Line { int size; }";
    let mapped = "package p; @OrderMapper interface Orders { Order read(String text); }";
    let client = "package p;
import org.springframework.web.client.RestTemplate;
class Client { Object f(RestTemplate rest) { return rest.getForObject(\"/a\", Order.class); } }";
    for caller in [("Orders.java", mapped), ("Client.java", client)] {
        let found = java(&[("Order.java", order), ("Line.java", line), caller], &[]);
        assert_eq!(found.field("Order", "total")["open"], json!("serialized"));
        assert_eq!(found.field("Line", "size")["open"], json!("serialized"));
    }
}

#[test]
fn a_file_that_does_not_parse_keeps_the_fields_it_names_open() {
    let broken = "class Broken { void f( { account.balance = 1; }";
    let found = java(&[("Account.java", ACCOUNT), ("Broken.java", broken)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("visible"));
}

#[test]
fn a_project_class_of_the_same_package_hides_the_imported_jdk_package() {
    let own = "package p; public class Duration { public int n; }";
    let holder = "package p;
import java.time.*;
class A {
    private Duration d; private Instant at;
    Duration d() { return d; } Instant at() { return at; }
}";
    let found = java(&[("Duration.java", own), ("A.java", holder)], &[]);
    assert_eq!(found.field("A", "d")["shared"], json!(true));
    assert_eq!(found.field("A", "at")["shared"], json!(false));
}

#[test]
fn an_inherited_or_nested_type_of_that_name_is_not_the_imported_one() {
    let base = "package q; public class B { public static class Duration { public int n; } }";
    let child = "package p;
import java.time.*;
class A extends q.B {
    private Duration d;
    Duration d() { return d; }
}";
    let nested = "package p;
import java.time.Instant;
class C {
    static class Instant { int n; }
    private Instant at;
    Instant at() { return at; }
}";
    let found = java(&[("B.java", base), ("A.java", child), ("C.java", nested)], &[]);
    assert_eq!(found.field("A", "d")["shared"], json!(true));
    assert_eq!(found.field("C", "at")["shared"], json!(true));
}
