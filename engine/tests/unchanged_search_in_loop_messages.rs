//! What a finding of `unchanged-search-in-loop` says, and what it is known by.
mod unchanged_search;

use serde_json::Value;

const SEARCH: &str = "type Node = { id: string; next: Node[] };
const size = (node: Node): number => node.next.reduce((sum, next) => sum + size(next), 1);
const half = (node: Node) => size(node) / 2;
";

fn one(text: &str) -> Value {
    let files = [("use.ts".to_string(), format!("{SEARCH}{text}"))];
    let found = unchanged_search::findings(&files);
    let [found] = found
        .try_into()
        .unwrap_or_else(|all| panic!("not one finding: {all:?}"));
    found
}

fn message(text: &str) -> String {
    one(text)["message"].as_str().expect("message").to_string()
}

#[test]
fn it_names_the_call_the_loop_and_the_fix() {
    let told = "`size(root)` searches a graph or tree again on every turn of the loop over `nodes`, although nothing \
                it reads changes in that loop, so it finds the same each time. Call it once before the loop and use \
                that answer in it.";
    let method = "export const shares = (root: Node, nodes: Node[]) => nodes.map((node) => size(node) / size(root));";
    let statement = "export function shares(root: Node, nodes: Node[]) {
  let sum = 0;
  for (const node of nodes) sum += size(node) / size(root);
  return sum;
}";
    assert_eq!(message(method), told);
    assert_eq!(message(statement), told);
}

#[test]
fn a_loop_that_goes_over_no_list_has_no_name() {
    let text = "export function fill(root: Node) {
  const names: string[] = [];
  while (names.length < size(root)) names.push('');
  return names;
}";
    let told = "`size(root)` searches a graph or tree again on every turn of this loop, although nothing it reads \
                changes in that loop, so it finds the same each time. Call it once before the loop and use that answer \
                in it.";
    assert_eq!(message(text), told);
}

#[test]
fn a_search_in_a_called_function_is_named() {
    let text = "export const shares = (root: Node, sizes: number[]) => sizes.map((each) => each / half(root));";
    let told = "`half(root)` searches a graph or tree again, in `size`, on every turn of the loop over `sizes`, \
                although nothing it reads changes in that loop, so it finds the same each time. Call it once before \
                the loop and use that answer in it.";
    assert_eq!(message(text), told);
}

#[test]
fn an_inner_function_belongs_to_the_one_that_holds_it() {
    let text = "function count(root: Node) {
  let total = 0;
  const visit = (node: Node) => { total++; node.next.forEach(visit); };
  visit(root);
  return total;
}
export const shares = (root: Node, sizes: number[]) => sizes.map((each) => each / count(root));";
    let told = message(text);
    assert!(
        told.starts_with("`count(root)` searches a graph or tree again on every turn"),
        "{told}"
    );
}

#[test]
fn it_names_the_outermost_loop_that_changes_nothing() {
    let both = "export const all = (root: Node, nodes: Node[]) =>
  nodes.flatMap((node) => node.next.map((next) => next.id.length / size(root)));";
    let inner = "export const all = (nodes: Node[]) =>
  nodes.flatMap((node) => node.next.map((next) => next.id.length / size(node)));";
    let fixed = "export const all = (root: Node, nodes: Node[]) =>
  ['a', 'b'].flatMap((kind) => nodes.map((node) => kind.length + node.id.length / size(root)));";
    assert!(message(fixed).contains("the loop over `nodes`,"), "{}", message(fixed));
    assert!(message(both).contains("the loop over `nodes`,"), "{}", message(both));
    assert!(
        message(inner).contains("the loop over `node.next`,"),
        "{}",
        message(inner)
    );
}

#[test]
fn a_long_call_is_shortened_to_its_function() {
    let text = "type Trees = { theFirstNodeOfTheTree: Node; theLastNodeOfTheTree: Node };
export const shares = (tree: Trees, sizes: number[]) =>
  sizes.map((each) => each / size({ id: 'both', next: [tree.theFirstNodeOfTheTree, tree.theLastNodeOfTheTree] }));";
    assert!(
        message(text).starts_with("`size(...)` searches a graph or tree again on every turn"),
        "{}",
        message(text)
    );
}

#[test]
fn it_is_known_by_the_function_and_not_by_the_loop() {
    let before = one("export const all = (root: Node, nodes: Node[]) => nodes.map((node) => size(node) / size(root));");
    let after = one("export const all = (top: Node, list: Node[]) => list.map((node) => size(node) / size(top));");
    assert_eq!(before["data"]["subject"], "size");
    assert_eq!(after["data"]["subject"], "size");
}
