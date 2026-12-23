use super::sites::Site;
use super::values::{self, listed};
use crate::context::calls::{Catch, Use};
use crate::engine::source::{named_children, parent, walk};
use crate::java::fields::Fields;
use tree_sitter::Node;

const LOOPS: &[&str] = &["if_statement", "while_statement", "do_statement", "for_statement"];
const BOUNDARIES: &[&str] = &["lambda_expression", "method_declaration", "constructor_declaration", "class_body"];
const TRIES: &[&str] = &["try_statement", "try_with_resources_statement"];

struct Walk {
    uses: Vec<Use>,
    followed: Vec<usize>,
}

pub fn of(site: &Site, call: Node) -> (Vec<Use>, Option<Catch>) {
    let mut walk = Walk { uses: Vec::new(), followed: Vec::new() };
    walk.value(site, call);
    (walk.uses, catch(site, call))
}

fn is(node: Node, field: &'static str, child: Node) -> bool {
    node.field(field).is_some_and(|found| found.id() == child.id())
}

fn text<'a>(site: &'a Site, node: Node) -> &'a str {
    site.unit.file.text_of(node)
}

fn written(child: Node) -> bool {
    parent(child).is_some_and(|above| {
        above.kind() == "update_expression" || (above.kind() == "assignment_expression" && is(above, "left", child))
    })
}

fn passed(site: &Site, list: Node, child: Node) -> Use {
    let all = listed(list);
    let position = all.iter().position(|argument| argument.id() == child.id()).unwrap_or(0);
    let call = parent(list);
    let into = call.and_then(|call| call.field("name").or_else(|| call.field("type")));
    let file = call.filter(|call| call.kind() == "method_invocation").and_then(|call| {
        let resolved = site.resolver.resolve_call(call)?;
        let at = site
            .table
            .named(&resolved.method.name)
            .iter()
            .find(|at| site.table.list[**at].class == resolved.declaring)?;
        Some(site.table.list[*at].function.file.clone())
    });
    let others = all.iter().enumerate().filter(|(at, _)| *at != position).map(|(_, it)| values::constant(site, *it));
    Use::Passed {
        into: into.map_or_else(String::new, |it| text(site, it).to_string()),
        file,
        position,
        others: others.collect(),
    }
}

impl Walk {
    fn check(&mut self, against: Option<String>) {
        self.uses.push(Use::Check { against });
    }

    fn value(&mut self, site: &Site, child: Node) {
        let Some(above) = parent(child) else { return };
        match above.kind() {
            "cast_expression" => self.value(site, above),
            "parenthesized_expression" => {
                let tested = parent(above).is_some_and(|it| LOOPS.contains(&it.kind()) && is(it, "condition", above));
                if tested { self.check(None) } else { self.value(site, above) }
            }
            "expression_statement" => {}
            "return_statement" => self.uses.push(Use::Returned),
            "lambda_expression" if is(above, "body", child) => self.uses.push(Use::Returned),
            "for_statement" if is(above, "condition", child) => self.check(None),
            "unary_expression" if above.field("operator").is_some_and(|it| text(site, it) == "!") => self.check(None),
            "ternary_expression" if is(above, "condition", child) => self.check(None),
            "ternary_expression" => self.value(site, above),
            "binary_expression" => self.binary(site, above, child),
            "method_invocation" if is(above, "object", child) => {
                let name = above.field("name").map_or_else(String::new, |it| text(site, it).to_string());
                let arguments = above.field("arguments").map(listed).unwrap_or_default();
                let constants = arguments.into_iter().map(|it| values::constant(site, it)).collect();
                self.uses.push(Use::Method { name, constants });
            }
            "field_access" if is(above, "object", child) && !written(above) => {
                let name = above.field("field").map_or_else(String::new, |it| text(site, it).to_string());
                self.uses.push(Use::Field { name });
            }
            "argument_list" => self.uses.push(passed(site, above, child)),
            "variable_declarator" if is(above, "value", child) => self.binding(site, above),
            _ => self.uses.push(Use::Opaque),
        }
    }

    fn binary(&mut self, site: &Site, above: Node, child: Node) {
        let operator = above.field("operator").map_or("", |it| text(site, it));
        let other = above.field(if is(above, "left", child) { "right" } else { "left" });
        match operator {
            "&&" | "||" => self.check(None),
            "==" | "!=" => match other.and_then(|it| values::constant(site, it)) {
                Some(value) => self.check(Some(value)),
                None => self.uses.push(Use::Opaque),
            },
            _ => self.uses.push(Use::Opaque),
        }
    }

    fn binding(&mut self, site: &Site, declarator: Node) {
        let declaration = parent(declarator).filter(|it| it.kind() == "local_variable_declaration");
        let scope = declaration.and_then(parent);
        let (Some(scope), Some(written_as)) = (scope, declarator.field("name")) else {
            self.uses.push(Use::Opaque);
            return;
        };
        if self.followed.contains(&declarator.id()) {
            return;
        }
        self.followed.push(declarator.id());
        let name = text(site, written_as);
        let mut references = Vec::new();
        let mut shadowed = false;
        walk(scope, |node| {
            if node.kind() != "identifier" || node.start_byte() <= written_as.start_byte() || text(site, node) != name {
                return;
            }
            let Some(above) = parent(node) else { return };
            match above.kind() {
                "field_access" if is(above, "field", node) => {}
                "method_invocation" if is(above, "name", node) => {}
                "method_reference" if named_children(above).last().is_some_and(|last| last.id() == node.id()) => {}
                _ if is(above, "name", node) || above.kind() == "inferred_parameters" => shadowed = true,
                _ => references.push(node),
            }
        });
        if shadowed {
            self.uses.push(Use::Opaque);
            return;
        }
        for reference in references {
            if written(reference) {
                self.uses.push(Use::Opaque);
            } else {
                self.value(site, reference);
            }
        }
    }
}

fn substitute(site: &Site, value: Node) -> Option<String> {
    let shown: String = text(site, value).split_whitespace().collect();
    let made =
        |kinds: &[&str]| kinds.iter().any(|kind| shown.starts_with(&format!("new{kind}<")) && shown.ends_with("()"));
    match shown.as_str() {
        "List.of()" | "Set.of()" | "Collections.emptyList()" | "Collections.emptySet()" => Some("[]".to_string()),
        "Map.of()" | "Collections.emptyMap()" => Some("{}".to_string()),
        "Optional.empty()" => Some("Optional.empty".to_string()),
        _ if made(&["ArrayList", "LinkedList", "HashSet"]) => Some("[]".to_string()),
        _ if made(&["HashMap", "LinkedHashMap", "TreeMap"]) => Some("{}".to_string()),
        _ => values::constant(site, value),
    }
}

fn handler(site: &Site, clause: Node, only: bool) -> Catch {
    let mut caught = Catch { only, ..Catch::default() };
    let statements = clause.field("body").map(named_children).unwrap_or_default();
    for statement in statements.into_iter().filter(|it| !it.kind().ends_with("comment")) {
        match statement.kind() {
            "return_statement" if caught.substitute.is_none() => {
                let value = named_children(statement).into_iter().next();
                caught.substitute = value.and_then(|value| substitute(site, value));
                caught.other |= value.is_some() && caught.substitute.is_none();
            }
            "throw_statement" => caught.rethrows = true,
            _ => caught.other = true,
        }
    }
    caught
}

fn leaves(finally: Node) -> bool {
    let mut found = false;
    walk(finally, |node| found |= matches!(node.kind(), "return_statement" | "throw_statement"));
    found
}

fn handled(site: &Site, statement: Node, body: Node, call: Node) -> Option<Catch> {
    let clauses = named_children(statement);
    let statements: Vec<Node> = named_children(body).into_iter().filter(|it| !it.kind().ends_with("comment")).collect();
    let only = statements.len() == 1 && statements[0].byte_range().contains(&call.start_byte());
    let mut handlers = clauses.iter().filter(|it| it.kind() == "catch_clause").map(|it| handler(site, *it, only));
    let mut caught = handlers.next()?;
    for next in handlers {
        caught.rethrows |= next.rethrows;
        caught.other |= next.other || next.substitute != caught.substitute;
    }
    if clauses.iter().any(|it| it.kind() == "finally_clause" && leaves(*it)) {
        (caught.substitute, caught.other) = (None, true);
    }
    Some(caught)
}

fn catch(site: &Site, call: Node) -> Option<Catch> {
    let mut child = call;
    while let Some(above) = parent(child) {
        if BOUNDARIES.contains(&above.kind()) {
            return None;
        }
        if TRIES.contains(&above.kind())
            && is(above, "body", child)
            && let Some(found) = handled(site, above, child, call)
        {
            return Some(found);
        }
        child = above;
    }
    None
}
