use super::{rows, units_in};
use serde_json::{Value, json};

fn node(kind: &str, children: &[&Value]) -> Value {
    json!({ "kind": kind, "children": children })
}

fn name(name: &str) -> Value {
    json!({ "kind": "name", "value": name, "text": name, "binding": "bound", "children": [] })
}

fn compared(left: &str, operator: &str, right: &str) -> Value {
    let number = json!({ "kind": "literal", "literal": "number", "value": right, "text": right, "children": [] });
    let text = format!("{left} {operator} {right}");
    json!({ "kind": "binary", "value": operator, "text": text, "children": [name(left), number] })
}

fn both(left: &Value, right: &Value) -> Value {
    json!({ "kind": "binary", "value": "&&", "text": "both", "children": [left, right] })
}

fn leave_if(line: u32, test: &Value) -> Value {
    let mut test = test.clone();
    test["start"] = json!(line);
    let leave = node("block", &[&json!({ "kind": "return", "start": line, "children": [] })]);
    json!({ "kind": "if", "start": line, "children": [test, leave, node("none", &[])] })
}

fn function(statements: &[&Value]) -> Value {
    let parameters = node("parameters", &[]);
    node(
        "function",
        &[&node("none", &[]), &parameters, &node("block", statements)],
    )
}

fn found(units: &[(Value, Value)]) -> Vec<Value> {
    let lines: Vec<String> = units
        .iter()
        .map(|(header, tree)| format!("{header}\n{tree}\n"))
        .collect();
    let rows = rows(&units_in(&lines.concat()));
    rows.iter()
        .flatten()
        .map(|row| serde_json::from_str(row).expect("a row"))
        .collect()
}

fn header(file: &str) -> Value {
    json!({ "file": file, "name": "A.f()", "final": true, "rules": ["decided-condition"] })
}

#[test]
fn a_condition_is_decided_by_the_one_that_left_before_it() {
    let tree = function(&[
        &leave_if(2, &compared("count", ">", "5")),
        &leave_if(3, &compared("count", ">", "7")),
    ]);
    let found = found(&[(header("A.java"), tree)]);
    assert_eq!(
        found,
        [json!({
            "rule": "decided-condition", "unit": 0, "line": 3, "condition": "count > 7", "verdict": "false",
            "part": "condition", "reason": "line 2 returns when `count > 5` is true",
        })]
    );
}

#[test]
fn an_operand_is_decided_by_the_one_before_it() {
    let test = both(&compared("count", ">", "7"), &compared("count", ">", "5"));
    let found = found(&[(header("a.go"), function(&[&leave_if(2, &test)]))]);
    let parts: Vec<_> = found
        .iter()
        .map(|row| (&row["condition"], &row["part"], &row["verdict"]))
        .collect();
    assert_eq!(parts, [(&json!("count > 5"), &json!("operand"), &json!("true"))]);
}

/// `if (!p) return; return (p && q) || (r && (q || p));` with the test in a helper.
#[test]
fn an_argument_that_a_helper_tests_on_two_levels_is_decided_at_each() {
    let chain = |operator: &str, left: Value, right: Value| json!({ "kind": "binary", "value": operator, "text": operator, "children": [left, right] });
    let test = chain(
        "||",
        chain("&&", name("p"), name("q")),
        chain("&&", name("r"), chain("||", name("q"), name("p"))),
    );
    let taken: Vec<Value> = ["p", "q", "r"]
        .iter()
        .map(|taken| node("parameter", &[&node("none", &[]), &name(taken)]))
        .collect();
    let parameters = node("parameters", &taken.iter().collect::<Vec<_>>());
    let helper = node(
        "function",
        &[
            &node("none", &[]),
            &parameters,
            &node("block", &[&node("return", &[&test])]),
        ],
    );
    let callee = json!({ "kind": "name", "value": "h", "text": "h", "binding": "free", "children": [] });
    let call = node("call", &[&callee, &name("p"), &name("q"), &name("r")]);
    let not = json!({ "kind": "unary", "value": "!", "text": "!p", "children": [name("p")] });
    let caller = function(&[&leave_if(2, &not), &node("return", &[&call])]);
    let mut declared = header("A.java");
    declared["name"] = json!("A.h(boolean,boolean,boolean)");
    let found = found(&[(declared, helper), (header("A.java"), caller)]);
    let decided: Vec<_> = found.iter().map(|row| (&row["unit"], &row["condition"])).collect();
    assert_eq!(decided, [(&json!(1), &json!("p")), (&json!(1), &json!("p"))]);
}

/// The Node version took a type of the project for a list when it was named like the word for one.
#[test]
fn a_type_named_list_is_no_list() {
    let size = json!({ "kind": "member", "value": "size", "text": "l.size", "children": [name("l")] });
    let zero = json!({ "kind": "literal", "literal": "number", "value": "0", "text": "0", "children": [] });
    let below = json!({ "kind": "binary", "value": "<", "text": "l.size < 0", "children": [size, zero] });
    let of_type = |kind: &str| {
        let kind = json!({ "kind": "type", "value": kind, "children": [] });
        let mut tree = function(&[&leave_if(2, &below)]);
        tree["children"][1] = node("parameters", &[&node("parameter", &[&kind, &name("l")])]);
        found(&[(header("A.kt"), tree)]).len()
    };
    assert_eq!([of_type("list"), of_type("List<String>")], [0, 1]);
}

#[test]
fn an_excepted_unit_and_one_that_is_no_function_have_no_findings() {
    let decided = function(&[
        &leave_if(2, &compared("count", ">", "5")),
        &leave_if(3, &compared("count", ">", "7")),
    ]);
    let mut excepted = header("A.java");
    excepted["rules"] = json!([]);
    let block = node("block", &[&decided]);
    assert!(found(&[(excepted, decided), (header("B.java"), block)]).is_empty());
}

#[test]
fn a_unit_that_crashes_does_not_stop_the_others() {
    let broken = function(&[&node("if", &[])]);
    let fine = function(&[
        &leave_if(2, &compared("count", ">", "5")),
        &leave_if(3, &compared("count", ">", "7")),
    ]);
    let found = found(&[(header("A.java"), broken), (header("B.java"), fine)]);
    let units: Vec<_> = found
        .iter()
        .map(|row| (&row["unit"], row.get("crash").is_some()))
        .collect();
    assert_eq!(units, [(&json!(0), true), (&json!(1), false)]);
}

#[test]
fn a_difference_that_overflows_is_a_slip_of_the_units_that_ask_for_it() {
    let int = json!({ "kind": "type", "value": "int", "children": [] });
    let zero = json!({ "kind": "literal", "literal": "number", "value": "0", "text": "0", "children": [] });
    let difference = json!({ "kind": "binary", "value": "-", "text": "a - b", "children": [name("a"), name("b")] });
    let below = json!({ "kind": "binary", "value": "<", "text": "a - b < 0", "children": [difference, zero] });
    let mut tree = function(&[&leave_if(2, &below)]);
    let parameter = |of: &str| node("parameter", &[&int, &name(of)]);
    tree["children"][1] = node("parameters", &[&parameter("a"), &parameter("b")]);
    let mut asks = header("A.java");
    asks["rules"] = json!(["decided-condition", "integer-slip"]);
    let found = found(&[(header("B.java"), tree.clone()), (asks, tree)]);
    let rows: Vec<_> = found
        .iter()
        .map(|row| (&row["rule"], &row["unit"], &row["text"]))
        .collect();
    assert_eq!(rows, [(&json!("integer-slip"), &json!(1), &json!("a - b < 0"))]);
}
