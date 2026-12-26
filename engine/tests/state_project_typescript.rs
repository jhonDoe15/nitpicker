mod state_support;

use serde_json::json;
use state_support::{Owners, project};

fn ts(files: &[(&str, &str)], flags: &[&str]) -> Owners {
    project("typescript", files, flags)
}

const ACCOUNT: &str = "export class Account {
  balance = 0;
  notes: string[] = [];
  owner = '';
}";

#[test]
fn a_write_from_another_file_is_listed_with_its_checks() {
    let other = "import { Account } from './account';
export function take(account: Account, amount: number) {
  if (amount > 0) account.balance = amount;
  account.notes.push('taken');
}";
    let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", other)], &[]);
    let balance = found.writes("Account", "balance");
    assert_eq!(balance.len(), 2);
    assert_eq!(balance[1]["other_instance"], json!(true));
    assert_eq!(balance[1]["checks"][0]["operator"], json!(">"));
    assert_eq!(found.method("Account", "take")["file"], json!("bank.ts"));
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
    assert_eq!(found.writes("Account", "notes")[1]["value"]["class"], json!("changed"));
}

#[test]
fn injected_new_and_subclass_receivers_resolve() {
    let other = "import { Account } from './account';
export class Bank {
  constructor(private account: Account) {}
  reset() { this.account.balance = 0; }
}
export class Saving extends Account {
  add() { this.balance += 1; }
}
export function open() {
  const made = new Account();
  made.balance = 5;
  return made;
}";
    let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", other)], &[]);
    assert_eq!(found.writes("Account", "balance").len(), 4);
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
}

#[test]
fn a_receiver_that_may_hold_the_class_opens_the_field() {
    for other in [
        "export function f(x: any) { x.balance = 1; }",
        "export function f(x: { balance: number }) { x.balance = 1; }",
        "import { Account } from '@alias/account'; export function f(x: Account) { x.balance = 1; }",
        "export function f(rows: any[]) { rows[0].balance++; }",
        "export const f = (x) => Object.assign(x, { balance: 1 });",
    ] {
        let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", other)], &[]);
        assert_eq!(
            found.field("Account", "balance")["open"],
            json!("unknown-receiver"),
            "{other}"
        );
        assert_eq!(found.field("Account", "owner")["open"], json!(null), "{other}");
    }
}

#[test]
fn an_unrelated_receiver_is_not_a_write() {
    let other = "class Ledger { private id = 0; balance = 0; add() { this.balance = 1; } }
export function f() { const o = { balance: 0 }; o.balance = 2; }
export function g(l: Ledger) { l.balance = 3; }";
    let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", other)], &[]);
    assert_eq!(found.writes("Account", "balance").len(), 1);
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
}

#[test]
fn reflection_binding_publishing_and_other_files_keep_fields_open() {
    let cases = [
        (
            "import { Account } from './account'; export function f(a: Account, k: string) { a[k] = 1; }",
            "reflective",
        ),
        (
            "import { Account } from './account'; export const f = (d) => plainToInstance(Account, d);",
            "serialized",
        ),
        ("export const f = () => 1; top.balance = 1;", "unknown-receiver"),
    ];
    for (other, reason) in cases {
        let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", other)], &[]);
        assert_eq!(found.field("Account", "balance")["open"], json!(reason), "{other}");
    }
    let top = "import { Account } from './account'; const a = new Account(); a.balance = 1;";
    let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", top)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("unrecognised"));
    let found = ts(&[("account.ts", ACCOUNT)], &["--published=account.ts"]);
    assert_eq!(found.field("Account", "balance")["open"], json!("visible"));
}

#[test]
fn a_name_is_resolved_in_its_own_scope() {
    let other = "import { Account } from './account';
export function one(account: Account) { account.balance = 1; }
export function all(rows: unknown[]) { rows.forEach((account) => account); }
export function loop(account: Account) {
  { const account = { balance: 0 }; account.balance = 2; }
  return [() => { account.balance = 3; }];
}";
    let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", other)], &[]);
    assert_eq!(found.writes("Account", "balance").len(), 3);
    assert_eq!(found.field("Account", "balance")["open"], json!(null));
}

fn open_after(base: &str, other: &str, field: &str) -> serde_json::Value {
    let found = ts(&[("account.ts", base), ("bank.ts", other)], &[]);
    found.field("Account", field)["open"].clone()
}

#[test]
fn a_subclass_opens_what_it_can_write_unseen() {
    let cases = [
        ("class Saving extends Account { balance = 5; }", "unrecognised"),
        (
            "class Saving extends Account { set(k: string) { this[k] = 1; } }",
            "reflective",
        ),
        (
            "class Saving extends Account { from(d: object) { Object.assign(this, d); } }",
            "reflective",
        ),
        (
            "export const f = () => plainToInstance(Saving, {}); class Saving extends Account {}",
            "serialized",
        ),
        ("export const f = () => register(Renamed);", "serialized"),
    ];
    for (other, reason) in cases {
        let other = format!("import {{ Account, Account as Renamed }} from './account';\n{other}");
        assert_eq!(open_after(ACCOUNT, &other, "balance"), json!(reason), "{other}");
    }
}

#[test]
fn literal_keys_on_an_unknown_target_open_those_fields() {
    for other in [
        "export const f = (x) => Object.assign(x, { 'balance': 1 });",
        "export const f = (x) => Object.assign(x, { ...{ balance: 1 } });",
        "export const f = (x) => Reflect.set(x, 'balance', 1);",
        "export const f = (x) => Object.defineProperty(x, 'balance', { value: 1 });",
    ] {
        assert_eq!(
            open_after(ACCOUNT, other, "balance"),
            json!("unknown-receiver"),
            "{other}"
        );
    }
}

#[test]
fn what_is_not_read_across_files_stays_open() {
    let anonymous = "export default class { total = 0; }";
    let found = ts(&[("account.ts", anonymous)], &[]);
    assert_eq!(found.field("<anonymous>", "total")["open"], json!("visible"));
    let twice = "namespace A { export class Account { balance = 0 } }
namespace B { export class Account { balance = 0 } }";
    let found = ts(&[("account.ts", twice)], &[]);
    assert_eq!(found.field("Account", "balance")["open"], json!("visible"));
    let shadowed = "import { Account } from './account';
export function f() { class Account { private id = 0; } }
export function g(a: Account) { a.balance = 1; }";
    assert_eq!(open_after(ACCOUNT, shadowed, "balance"), json!("unknown-receiver"));
}

#[test]
fn private_fields_and_components_keep_the_unread_write_check() {
    let counter = "export class Account { private balance = 0; set(o: Account, p) { [o.balance] = p; } }";
    assert_eq!(open_after(counter, "", "balance"), json!("unrecognised"));
    let component = "import { useState } from 'react';
export function Account() { let [balance, set] = useState(0); balance = 3; return balance; }";
    assert_eq!(open_after(component, "", "balance"), json!("unrecognised"));
}

#[test]
fn a_value_that_leaves_a_field_is_shared() {
    for other in [
        "export function f(a: Account) { const { notes } = a; notes.push('x'); }",
        "export function f({ notes }: Account) { notes.push('x'); }",
        "export function f(a: Account) { const b = a.notes || []; b.push('x'); }",
        "export function f(a: Account) { const b = () => a.notes; b().push('x'); }",
        "export function f(a: Account) { for (const n of a.notes) n.x = 1; }",
        "export function f(a: Account) { a.notes.at(0)!.x = 1; }",
        "export function f(a: Account) { a.notes.find(Boolean)!.x = 1; }",
    ] {
        let other = format!("import {{ Account }} from './account';\n{other}");
        let found = ts(&[("account.ts", ACCOUNT), ("bank.ts", &other)], &[]);
        assert_eq!(found.field("Account", "notes")["shared"], json!(true), "{other}");
    }
}

#[test]
fn static_and_constructor_modifiers_leave_a_class_structural() {
    let other = "class Ledger { private static one: Ledger; private constructor() {} balance = 0; }
export function f(l: Ledger) { l.balance = 3; }";
    assert_eq!(open_after(ACCOUNT, other, "balance"), json!("unknown-receiver"));
}
