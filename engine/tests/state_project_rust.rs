mod state_support;

use serde_json::json;
use state_support::{Owners, project};

const ACCOUNT: &str = "pub struct Account { pub balance: u8, pub notes: Vec<u8>, pub owner: u8, hidden: u8 }";

fn rust(files: &[(&str, &str)], flags: &[&str]) -> Owners {
    project("rust", files, flags)
}

fn open_after(other: &str, field: &str) -> serde_json::Value {
    let found = rust(&[("account.rs", ACCOUNT), ("bank.rs", other)], &[]);
    found.field("Account", field)["open"].clone()
}

#[test]
fn writes_from_other_files_are_listed_with_their_checks() {
    let other = "use crate::account::Account;
fn take(account: &mut Account, amount: u8) {
  if amount > 0 { account.balance = amount; }
  account.notes.push(1);
}
fn open() -> Account { Account { balance: 1, notes: Vec::new(), owner: 2, hidden: 3 } }";
    let found = rust(&[("account.rs", ACCOUNT), ("bank.rs", other)], &[]);
    let balance = found.writes("Account", "balance");
    assert_eq!(balance.len(), 2);
    assert_eq!(balance[0]["checks"][0]["operator"], json!(">"));
    assert_eq!(found.method("Account", "take")["file"], json!("bank.rs"));
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
    assert_eq!(found.writes("Account", "notes")[0]["value"]["class"], json!("changed"));
}

#[test]
fn an_impl_in_another_file_writes_through_self() {
    let other = "impl Account { fn clear(&mut self) { self.balance = 0; } }";
    let found = rust(&[("account.rs", ACCOUNT), ("bank.rs", other)], &[]);
    assert_eq!(found.writes("Account", "balance")[0]["other_instance"], json!(false));
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
}

#[test]
fn what_cannot_be_listed_opens_the_field() {
    let cases = [
        ("fn f() { let mut a = make(); a.balance = 1; }", "unknown-receiver"),
        ("fn f<C>(a: &mut C) { a.balance = 1; }", "unknown-receiver"),
        ("fn f(a: &mut Account) { change(&mut a.balance); }", "borrowed"),
        ("fn f(a: &mut Account) { set!(a.balance, 1); }", "unrecognised"),
        (
            "fn f(a: &mut Account) { assert!({ a.balance = 1; true }); }",
            "unrecognised",
        ),
        (
            "fn f() { let all = vec![Account { balance: 1, notes: vec![], owner: 0, hidden: 0 }]; }",
            "unrecognised",
        ),
        (
            "static TOP: Account = Account { balance: 1, notes: Vec::new(), owner: 0, hidden: 0 };",
            "unrecognised",
        ),
        (
            "macro_rules! reset { ($a:ident) => { $a.balance = 0 }; }",
            "unrecognised",
        ),
    ];
    for (other, reason) in cases {
        assert_eq!(open_after(other, "balance"), json!(reason), "{other}");
    }
}

#[test]
fn a_name_that_may_mean_another_type_is_not_matched() {
    for other in [
        "pub struct Account { pub balance: u8 }",
        "type Savings = crate::account::Account;",
        "use crate::account::Account as Savings;",
        "enum Kind { Account { balance: u8 } }",
    ] {
        assert_eq!(open_after(other, "balance"), json!("visible"), "{other}");
    }
}

#[test]
fn another_known_type_is_not_a_write_unless_it_derefs() {
    let ledger = "pub struct Ledger { balance: u8 }
fn f(l: &mut Ledger) { l.balance = 1; change(&mut l.balance); }";
    assert_eq!(open_after(ledger, "balance"), json!("never-written"));
    let wrapper = "pub struct Wrapper;
impl std::ops::DerefMut for Wrapper {}
fn f(w: &mut Wrapper) { w.balance = 1; }";
    assert_eq!(open_after(wrapper, "balance"), json!("unknown-receiver"));
}

#[test]
fn private_fields_follow_child_modules() {
    let parent = "mod child;
pub struct Account { balance: u8 }
impl Account { fn new() -> Self { Self { balance: 0 } } }";
    let child = "fn f(a: &mut super::Account) { a.balance = 1; }";
    let found = rust(&[("account.rs", parent), ("account/child.rs", child)], &[]);
    assert_eq!(found.writes("Account", "balance").len(), 2);
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
    let found = rust(&[("account.rs", parent)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("child-module"));
    let stranger = "fn f() { let mut x = make(); x.hidden = 1; }";
    assert_eq!(open_after(stranger, "hidden"), json!("never-written"));
}

#[test]
fn published_unread_and_defaults() {
    let found = rust(&[("account.rs", ACCOUNT)], &["--published=account.rs"]);
    assert_eq!(found.field("Account", "balance")["open"], json!("visible"));
    let found = rust(
        &[("account.rs", ACCOUNT), ("view.kt", "balance = 1")],
        &["--other=view.kt"],
    );
    assert_eq!(found.field("Account", "balance")["open"], json!("visible"));
    assert_eq!(found.field("Account", "owner")["open"], json!("never-written"));
    let derived = "#[derive(Default)] pub struct Account { pub balance: u8 }";
    let found = rust(&[("account.rs", derived)], &[]);
    assert_eq!(
        found.writes("Account", "balance")[0]["value"]["class"],
        json!("default")
    );
}

#[test]
fn writes_hidden_in_patterns_and_macros_open_the_field() {
    for other in [
        "fn f(a: &mut Account) { assert!(change(&mut a.balance)); }",
        "fn f(a: &mut Account) { assert!({ a.balance <<= 1; true }); }",
        "fn f(a: &mut Account) { [a.balance, _] = [1, 2]; }",
        "fn f(a: &mut Account, p: P) { P(a.balance, _) = p; }",
        "fn f(a: &mut Account, p: Q) { Q { q: a.balance } = p; }",
        "fn f(v: &mut Vec<Account>) { for Account { balance, .. } in v.iter_mut() { *balance = 9; } }",
    ] {
        assert_eq!(open_after(other, "balance"), json!("unrecognised"), "{other}");
    }
    assert_eq!(
        open_after("fn f(a: &mut Account) { assert!(a.notes.pop().is_some()); }", "notes"),
        "unrecognised"
    );
}

#[test]
fn a_change_inside_a_field_shares_it() {
    let team = "pub struct Team { players: Vec<Player>, one: std::cell::Cell<u8> }
impl Team { fn hit(&mut self) { self.players[0].hit(); } }";
    let found = rust(&[("team.rs", team)], &[]);
    assert_eq!(found.field("Team", "players")["shared"], json!(true));
    assert_eq!(found.field("Team", "one")["shared"], json!(true));
}

#[test]
fn derefs_generics_and_qualified_names_are_not_another_type() {
    let ledger = "pub struct Ledger; pub struct T;";
    for other in [
        "#[derive(Deref, DerefMut)]\n#[repr(transparent)]\npub struct W(Account);\nfn f(w: &mut W) { w.balance = 1; }",
        "fn f<H: Has>(a: &mut H::Ledger) { a.balance = 1; }",
        "fn f<T: Target>(a: &mut T) { a.balance = 1; }",
    ] {
        let other = format!("{ledger}\n{other}");
        assert_eq!(open_after(&other, "balance"), json!("unknown-receiver"), "{other}");
    }
}

#[test]
fn every_module_below_must_be_listed() {
    let parent = "mod inner { mod deep; }\npub struct Account { balance: u8 }";
    let found = rust(&[("account.rs", parent), ("account/deep.rs", "")], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("child-module"));
    let parent = "mod child;\npub struct Account { balance: u8 }";
    let found = rust(&[("account.rs", parent), ("account/child.rs", "mod grand;")], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("child-module"));
}

#[test]
fn a_moved_module_is_followed() {
    let parent = "#[path = \"account_moved.rs\"]\nmod child;\npub struct Account { balance: u8 }";
    let child = "fn f(a: &mut super::Account) { a.balance = 1; }";
    let found = rust(&[("account.rs", parent), ("account_moved.rs", child)], &[]);
    assert_eq!(found.writes("Account", "balance").len(), 1);
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
}
