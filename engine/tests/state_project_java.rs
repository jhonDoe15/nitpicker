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
    let files = [("Account.java", ACCOUNT), ("Names.java", strings), ("View.kt", "account.name = 1")];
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
