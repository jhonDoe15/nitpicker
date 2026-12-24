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
        assert_eq!(found.field("Account", "balance")["open"], json!("unknown-receiver"), "{other}");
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
        ("import { Account } from './account'; export function f(a: Account, k: string) { a[k] = 1; }", "reflective"),
        ("import { Account } from './account'; export const f = (d) => plainToInstance(Account, d);", "serialized"),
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
