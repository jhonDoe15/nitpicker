//! What a finding of `lossy-json-type` says, and what it is known by.
mod lossy_json;

use serde_json::Value;

fn one(files: &[(&str, &str)]) -> Value {
    let files: Vec<(String, String)> = files
        .iter()
        .map(|(file, text)| (file.to_string(), text.to_string()))
        .collect();
    let [found] = lossy_json::findings(&files)
        .try_into()
        .unwrap_or_else(|all| panic!("not one finding: {all:?}"));
    found
}

fn message(text: &str) -> String {
    one(&[("load.ts", text)])["message"]
        .as_str()
        .expect("message")
        .to_string()
}

fn subject(text: &str) -> String {
    one(&[("load.ts", text)])["data"]["subject"]
        .as_str()
        .expect("subject")
        .to_string()
}

#[test]
fn it_names_the_type_the_member_and_the_fix() {
    let text = "interface Order { id: string; createdAt: Date }
export const load = async (response: Response): Promise<Order> => response.json();";
    let told = "`Order` is declared with a `Date` in `createdAt`, but this value comes from JSON, where a `Date` \
                arrives as a string, so its methods throw. Convert it where the value is read, or declare what JSON \
                holds.";
    assert_eq!(message(text), told);
}

#[test]
fn a_copy_through_json_is_told_to_use_structured_clone() {
    let text = "interface Order { id: string; createdAt: Date }
export const copy = (order: Order): Order => JSON.parse(JSON.stringify(order));";
    let told = "`Order` is declared with a `Date` in `createdAt`, but this value comes from JSON, where a `Date` \
                arrives as a string, so its methods throw. Copy the value with `structuredClone`, which keeps it.";
    assert_eq!(message(text), told);
}

#[test]
fn rows_flattened_for_a_client_component_are_not_told_to_use_structured_clone() {
    let page = "import { View } from './view';
export const Page = ({ order }: { order: Order }) => <View order={JSON.parse(JSON.stringify(order))} />;
interface Order { id: string; createdAt: Date }";
    let view = "'use client';
interface Order { id: string; createdAt: Date }
export const View = ({ order }: { order: Order }) => <p>{order.createdAt.getFullYear()}</p>;";
    let found = one(&[("page.tsx", page), ("view.tsx", view)]);
    let told = "`Order` is declared with a `Date` in `createdAt`, but this value comes from JSON, where a `Date` \
                arrives as a string, so its methods throw. Convert it where the value is read, or declare what JSON \
                holds.";
    assert_eq!(found["message"], told);
}

#[test]
fn a_big_number_has_no_methods_to_throw() {
    let text = "interface Total { sum: bigint }\nexport const load = (text: string) => JSON.parse(text) as Total;";
    let told = "`Total` is declared with a `bigint` in `sum`, but this value comes from JSON, where a `bigint` arrives \
                as a string or a number, so calculating with it goes wrong. Convert it where the value is read, or \
                declare what JSON holds.";
    assert_eq!(message(text), told);
}

#[test]
fn an_address_arrives_as_a_string_and_bytes_as_an_object() {
    let text = "interface Photo { link: URL; bytes: Uint8Array }
export const load = (text: string) => JSON.parse(text) as Photo;";
    let told = "`Photo` is declared with a `URL` in `link` and with a `Uint8Array` in `bytes`, but this value comes \
                from JSON, where a `URL` arrives as a string and a `Uint8Array` arrives as a plain object, so its \
                methods throw. Convert it where the value is read, or declare what JSON holds.";
    assert_eq!(message(text), told);
}

#[test]
fn a_method_of_a_class_is_told_to_make_an_instance() {
    let text = "class User { constructor(public name: string) {} greet() { return `Hello ${this.name}`; } }
export const greet = (text: string) => { const user = JSON.parse(text) as User; return user.greet(); };";
    let told = "`User` is declared with the method `greet`, but this value comes from JSON, where an instance of a \
                class arrives as a plain object, so calling it throws. Make a `User` of it where the value is read, or \
                declare what JSON holds.";
    assert_eq!(message(text), told);
}

#[test]
fn a_type_given_to_a_wrapper_is_named_as_written() {
    let api = "export async function api<T>(url: string): Promise<T> { return (await fetch(url)).json(); }";
    let load = "import { api } from './api';
interface Order { id: string; createdAt: Date }
export const load = () => api<Order[]>('/orders');";
    let found = one(&[("api.ts", api), ("load.ts", load)]);
    assert!(
        found["message"]
            .as_str()
            .expect("message")
            .starts_with("`Order[]` is declared with a `Date`")
    );
}

#[test]
fn it_is_known_by_the_function_it_stands_in() {
    let order = "interface Order { id: string; at: Date }";
    let cases = [
        (
            "load",
            "export const load = (text: string) => { const raw = JSON.parse(text) as Order; return raw; };",
        ),
        (
            "load",
            "export function load(text: string): Order { return JSON.parse(text); }",
        ),
        (
            "Store.load",
            "export class Store { load(text: string): Order { return JSON.parse(text); } }",
        ),
        (
            "api.load",
            "export const api = { load: (text: string): Order => JSON.parse(text) };",
        ),
        (
            "saved",
            "export const saved: Order = JSON.parse(localStorage.getItem('saved')!);",
        ),
    ];
    for (known, code) in cases {
        assert_eq!(subject(&format!("{order}\n{code}")), known, "{code}");
    }
}

#[test]
fn it_stays_the_same_when_the_type_changes_or_half_of_it_is_fixed() {
    let load = |fields: &str, name: &str, code: &str| {
        subject(&format!(
            "interface {name} {{ {fields} }}\nexport const load = (text: string): {name} => {code};"
        ))
    };
    let known = load("at: Date; until: Date", "Order", "JSON.parse(text)");
    assert_eq!(load("at: Date", "Order", "JSON.parse(text)"), known);
    assert_eq!(load("at: Date; until: Date", "Purchase", "JSON.parse(text)"), known);
    assert_eq!(
        load("at: Date; until: Date", "Order", "(\n  JSON.parse(text)\n)"),
        known
    );
}
