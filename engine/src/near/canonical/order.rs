use super::effects::{accesses_of, is_stable};
use crate::near::keys::{KeyMode, key_of};
use crate::near::tree::{Text, Tree, compare_text};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

pub struct OrderContext<'a> {
    pub escaping: HashSet<Option<Text>>,
    pub mode: KeyMode<'a>,
}

fn movable(statement: &Tree, escaping: &HashSet<Option<Text>>) -> bool {
    if !statement.is("declare") {
        return false;
    }
    let (name, value) = (statement.children.get(1), statement.children.get(2));
    name.is_some_and(|name| name.is_bound() && !escaping.contains(&name.value))
        && is_stable(value.expect("near-duplicate tree: declared value"), escaping)
}

/// The statements that touched a name last: a later one waits for the earlier ones through these.
#[derive(Default)]
struct Touched {
    writer: Option<usize>,
    readers: Vec<usize>,
}

/// How many statements each one waits for, and which ones wait for it. A pair counts once for each reason to wait.
fn waiting_counts(statements: &[Tree], movable_items: &[bool]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut touched: HashMap<Option<Text>, Touched> = HashMap::new();
    let mut waiting = vec![0; statements.len()];
    let mut after = vec![Vec::new(); statements.len()];
    let mut fixed: Option<usize> = None;
    for (index, statement) in statements.iter().enumerate() {
        let access = accesses_of(statement);
        let mut earlier: Vec<usize> = Vec::new();
        if !movable_items[index] {
            earlier.extend(fixed.replace(index));
        }
        for name in access.reads.difference(&access.writes) {
            let name = touched.entry(name.clone()).or_default();
            earlier.extend(name.writer);
            name.readers.push(index);
        }
        for name in access.writes {
            let name = touched.entry(name).or_default();
            earlier.extend(name.writer.replace(index));
            earlier.append(&mut name.readers);
        }
        waiting[index] = earlier.len();
        for other in earlier {
            after[other].push(index);
        }
    }
    (waiting, after)
}

pub fn canonical_order(statements: Vec<Tree>, context: &OrderContext) -> Vec<Tree> {
    let movable_items: Vec<bool> = statements
        .iter()
        .map(|statement| movable(statement, &context.escaping))
        .collect();
    if statements.len() < 2 || !movable_items.contains(&true) {
        return statements;
    }
    let (mut waiting, after) = waiting_counts(&statements, &movable_items);
    let keys: Vec<String> = statements
        .iter()
        .map(|statement| key_of(statement, &context.mode))
        .collect();
    let mut order: Vec<usize> = (0..statements.len()).collect();
    order.sort_by(|left, right| compare_text(&keys[*left], &keys[*right]).then(left.cmp(right)));
    let mut rank = vec![0; statements.len()];
    for (position, index) in order.iter().enumerate() {
        rank[*index] = position;
    }
    let is_ready = |index: &usize| waiting[*index] == 0;
    let mut ready: BinaryHeap<Reverse<usize>> = (0..statements.len())
        .filter(is_ready)
        .map(|index| Reverse(rank[index]))
        .collect();
    let mut placed = Vec::with_capacity(statements.len());
    while let Some(Reverse(first)) = ready.pop() {
        let next = order[first];
        for later in &after[next] {
            waiting[*later] -= 1;
            if waiting[*later] == 0 {
                ready.push(Reverse(rank[*later]));
            }
        }
        placed.push(statements[next].clone());
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::near::canonical::effects::escaping_names;
    use crate::near::keys::OWN;
    use crate::near::search::parse_tree;
    use serde_json::{Value, json};

    fn name(name: &str) -> Value {
        json!({ "kind": "name", "value": name, "binding": "bound" })
    }

    /// `const <declared> = <read>`
    fn declare(declared: &str, read: &str) -> Value {
        json!({ "kind": "declare", "value": "const", "children": [{ "kind": "none" }, name(declared), name(read)] })
    }

    /// `<written> = <read>`
    fn assign(written: &str, read: &str) -> Value {
        let assignment = json!({ "kind": "assign", "value": "=", "children": [name(written), name(read)] });
        json!({ "kind": "evaluate", "children": [assignment] })
    }

    fn statements(written: &[Value]) -> Vec<Tree> {
        let block = json!({ "kind": "block", "children": written });
        parse_tree(&block.to_string()).expect("tree").children.clone()
    }

    fn links(statements: &[Tree]) -> Vec<Vec<usize>> {
        let movable_items = vec![true; statements.len()];
        waiting_counts(statements, &movable_items).1
    }

    #[test]
    fn a_write_waits_for_the_reads_since_the_last_write() {
        let written = [
            assign("a", "z"),
            declare("b", "a"),
            declare("c", "a"),
            assign("a", "z"),
            declare("d", "a"),
        ];
        assert_eq!(
            links(&statements(&written)),
            [vec![1, 2, 3], vec![3], vec![3], vec![4], vec![]]
        );
    }

    #[test]
    fn declarations_move_only_past_statements_that_touch_none_of_their_names() {
        let written = [
            declare("x", "b"),
            assign("b", "a"),
            declare("y", "b"),
            declare("w", "a"),
        ];
        let block = statements(&written);
        let context = OrderContext {
            escaping: escaping_names(&block[0]),
            mode: OWN,
        };
        let ordered = canonical_order(block, &context);
        let names: Vec<&str> = ordered
            .iter()
            .filter(|statement| statement.is("declare"))
            .filter_map(|statement| statement.children[1].value.as_deref())
            .collect();
        assert_eq!(names, ["w", "x", "y"]);
    }

    #[test]
    fn links_grow_with_the_statements_not_with_their_pairs() {
        let count = 2_000;
        let written = vec![assign("a", "a"); count];
        let linked: usize = links(&statements(&written)).iter().map(Vec::len).sum();
        assert_eq!(linked, count - 1);
    }
}
