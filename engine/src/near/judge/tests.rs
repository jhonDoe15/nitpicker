use super::copies;
use crate::near::search::{parse_tree, prepare};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn free(name: &str) -> Value {
    json!({ "kind": "name", "value": name, "binding": "free" })
}

fn block(statements: &[Value]) -> Value {
    json!({ "kind": "block", "children": statements })
}

fn call(name: &str, argument: &str) -> Value {
    let argument = json!({ "kind": "literal", "literal": "string", "value": argument });
    let callee = free(name);
    json!({ "kind": "evaluate", "children": [{ "kind": "call", "children": [callee, argument] }] })
}

fn guard(condition: &str, result: &str) -> Value {
    let leave = json!({ "kind": "return", "children": [free(result)] });
    json!({ "kind": "if", "children": [free(condition), block(&[leave]), { "kind": "none" }] })
}

/// A list of calls to `name`, long enough to be searched.
fn work(name: &str) -> Vec<Value> {
    (0..12).map(|at| call(name, &at.to_string())).collect()
}

/// As long as `work`, with more differences than a copy may have.
fn unlike_work() -> Vec<Value> {
    [&work("read")[..6], &work("log")[..6]].concat()
}

fn function(statements: &[Value]) -> Value {
    let parameters = json!({ "kind": "parameters", "children": [] });
    json!({ "kind": "function", "children": [{ "kind": "none" }, parameters, block(statements)] })
}

/// Which functions are read, and the pairs of the first list, when every two functions are searched as a pair.
fn judged(functions: &[Value], variants: &[Vec<usize>]) -> (Vec<bool>, Vec<(usize, usize)>) {
    let tree = |at: usize| parse_tree(&functions[at].to_string()).expect("tree");
    let prepared: Vec<_> = (0..functions.len()).map(|at| prepare(tree(at))).collect();
    let count = functions.len() - variants.len();
    let mut choices: Vec<Vec<usize>> = (0..count).map(|at| vec![at]).collect();
    let lists = [choices.clone(), {
        variants
            .iter()
            .for_each(|options| choices[options[1]].clone_from(options));
        choices
    }];
    let every_pair: BTreeSet<(usize, usize)> = (0..count)
        .flat_map(|left| (left + 1..count).map(move |right| (left, right)))
        .collect();
    let members = |list: &[Vec<usize>]| list.iter().map(|options| options[0]).collect::<Vec<_>>();
    let found = lists.iter().map(|list| (members(list), every_pair.clone())).collect();
    let (is_read, found) = copies(&prepared, &lists, found, &tree);
    (is_read, found[0].1.iter().copied().collect())
}

#[test]
fn only_functions_that_differ_in_a_few_values_are_a_pair() {
    let mut other_value = work("write");
    other_value[3] = call("write", "another");
    let functions = [work("write"), other_value, unlike_work()].map(|body| function(&body));
    let (is_read, pairs) = judged(&functions, &[]);
    assert_eq!((is_read, pairs), (vec![true, true, false], vec![(0, 1)]));
}

#[test]
fn functions_with_a_shared_run_of_statements_are_a_pair() {
    let with_rest = |rest: Value| function(&[work("write"), vec![rest]].concat());
    let functions = [
        with_rest(guard("closed", "nothing")),
        with_rest(json!({ "kind": "while", "children": [free("open"), block(&[])] })),
    ];
    assert_eq!(judged(&functions, &[]).1, [(0, 1)]);
}

#[test]
fn functions_that_decide_between_the_same_results_are_read_without_a_pair() {
    let deciding = |guards: &[Value], name: &str| {
        let inner = work(name).into_iter().map(|statement| statement["children"][0].clone());
        let result =
            json!({ "kind": "return", "children": [{ "kind": "new", "children": inner.collect::<Vec<_>>() }] });
        function(&[guards, &[result]].concat())
    };
    let functions = [
        deciding(&[guard("a", "one"), guard("b", "two")], "write"),
        deciding(&[guard("c", "two"), guard("d", "one")], "write"),
        deciding(&[guard("a", "one"), guard("b", "three")], "write"),
        deciding(&[guard("a", "one"), guard("b", "two")], "read"),
        deciding(&[guard("a", "one")], "write"),
    ];
    let prepared: Vec<_> = functions
        .iter()
        .map(|tree| prepare(parse_tree(&tree.to_string()).expect("tree")))
        .collect();
    let tree = |at: usize| parse_tree(&functions[at].to_string()).expect("tree");
    let lists = [(0..functions.len()).map(|at| vec![at]).collect::<Vec<_>>()];
    let found = vec![((0..functions.len()).collect(), BTreeSet::new())];
    let (is_read, _) = copies(&prepared, &lists, found, &tree);
    assert_eq!(is_read, [true, true, false, false, false]);
}

#[test]
fn a_copy_of_a_variant_is_read_with_the_function_it_stands_for() {
    let calls_a_helper = function(&[work("write")[..4].to_vec(), vec![call("rest", "of the work"); 9]].concat());
    let write = function(&work("write"));
    let functions = [write.clone(), calls_a_helper, function(&unlike_work()), write];
    let (is_read, pairs) = judged(&functions, &[vec![3, 1]]);
    assert_eq!((is_read, pairs), (vec![true, true, false, true], vec![(0, 1)]));
}
