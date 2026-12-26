use crate::context::state::facts::{Step, Value};
use crate::context::state::rust::{Lower, children};
use tree_sitter::Node;

pub(crate) const MUTATING: &[&str] = &[
    "push",
    "pop",
    "insert",
    "remove",
    "clear",
    "take",
    "replace",
    "extend",
    "retain",
    "truncate",
    "drain",
    "append",
    "get_or_insert",
    "get_or_insert_with",
    "sort",
    "sort_by",
    "sort_by_key",
    "sort_unstable",
    "reverse",
    "dedup",
    "push_back",
    "push_front",
    "pop_back",
    "pop_front",
    "push_str",
    "fetch_add",
    "fetch_sub",
    "store",
    "swap",
    "set",
];
pub(crate) const READING: &[&str] = &[
    "len",
    "is_empty",
    "get",
    "contains",
    "contains_key",
    "iter",
    "clone",
    "as_ref",
    "as_str",
    "as_deref",
    "is_some",
    "is_none",
    "first",
    "last",
    "starts_with",
    "ends_with",
    "to_string",
    "to_owned",
    "to_vec",
    "cmp",
    "eq",
    "load",
];
pub(crate) const READ_ONLY_MACROS: &[&str] = &[
    "write",
    "writeln",
    "format",
    "format_args",
    "print",
    "println",
    "eprint",
    "eprintln",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "panic",
    "vec",
    "matches",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "log",
];
pub(super) const FAILING: &[&str] = &["panic", "bail", "unreachable", "todo", "unimplemented"];

pub(super) fn short_circuit(operator: Option<&str>) -> bool {
    matches!(operator, Some("&&" | "||"))
}

impl Lower<'_> {
    pub(super) fn call(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(function) = node.child_by_field_name("function") else {
            return;
        };
        let object = function
            .child_by_field_name("value")
            .filter(|_| function.kind() == "field_expression");
        self.expression(object.unwrap_or(function), out);
        let arguments = node.child_by_field_name("arguments");
        if let Some(list) = arguments {
            self.expression(list, out);
        }
        let own = self.own_method(function).map(|name| {
            let count = arguments.map_or(0, |list| children(list).len());
            format!("{name}/{count}")
        });
        out.push(Step::Call { own, may_throw: false });
        if ["swap", "replace", "take"]
            .iter()
            .any(|moving| self.text(function).ends_with(&format!("mem::{moving}")))
        {
            self.moved(arguments);
        }
        if let (Some(target), Some(name)) = (object, function.child_by_field_name("field")) {
            self.called_on(node, target, self.text(name), out);
        }
    }

    /// The method of the owner that a call names, through `self` or `Self`.
    fn own_method(&self, function: Node) -> Option<&str> {
        let object = function.child_by_field_name("value");
        match (object, function.child_by_field_name("field")) {
            (Some(object), Some(name)) if function.kind() == "field_expression" && self.on_self(object) => {
                Some(self.text(name))
            }
            _ => self
                .text(function)
                .strip_prefix("Self::")
                .filter(|_| self.implementing()),
        }
    }

    /// What a method called on a field, or on something a field holds, does to that field.
    fn called_on(&mut self, node: Node, target: Node, name: &str, out: &mut Vec<Step>) {
        if READING.contains(&name) {
            return;
        }
        let Some((field, holder)) = self.field_of(target) else {
            self.lent(target);
            return;
        };
        if !MUTATING.contains(&name) {
            self.shared.insert(field);
            return;
        }
        self.accounted.insert(target.id());
        if let Some(other) = self.receiver(&field, holder) {
            let value = if name == "take" {
                Value::Null
            } else {
                Value::Changed { by: name.to_string() }
            };
            self.write(node, field, value, other, out);
        }
    }

    fn lent(&mut self, target: Node) {
        let mut current = target;
        loop {
            let holder = match current.kind() {
                "field_expression" => current.child_by_field_name("value"),
                "index_expression" | "parenthesized_expression" | "unary_expression" => current.named_child(0),
                _ => None,
            };
            let Some(holder) = holder else { return };
            current = holder;
            if let Some((field, _)) = self.field_of(current) {
                self.shared.insert(field);
                return;
            }
        }
    }
}
