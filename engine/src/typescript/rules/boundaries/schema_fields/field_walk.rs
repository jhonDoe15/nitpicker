//! `field-walk`: the unchecked leaf a schema field is built from, looking through wrappers, containers and
//! constants, and the forms of a call that let unknown keys through.
use super::forms::{Element, Leaf as FormLeaf, LooseForm, Rest, SchemaLibrary};
use super::library_nodes::property_name;
use crate::typescript::rules::boundaries::schema_receivers::Receivers;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::constant_initializer;
use crate::typescript::strings::is_space;

const MAX_ALIAS_DEPTH: usize = 3;

pub struct Leaf {
    pub library: &'static SchemaLibrary,
    pub display: String,
    pub cast: bool,
}

fn static_properties(object: Node) -> Vec<Node> {
    object
        .nodes("properties")
        .into_iter()
        .filter(|entry| entry.is("Property") && !entry.flag("computed"))
        .collect()
}

/// `recordValue`: the `value` entry of an options object.
pub fn record_value(argument: Option<Node>) -> Vec<Node> {
    let Some(argument) = argument.filter(|argument| argument.is("ObjectExpression")) else {
        return Vec::new();
    };
    let found = static_properties(argument)
        .into_iter()
        .find(|entry| entry.node("key").and_then(|key| key.name()).as_deref() == Some("value"));
    found.and_then(|entry| entry.node("value")).into_iter().collect()
}

fn arguments(call: Node) -> Vec<Node> {
    call.list("arguments").into_iter().flatten().collect()
}

impl<'v> Receivers<'_, 'v, '_> {
    fn is_method_call(&self, node: Node<'v>) -> bool {
        node.is("CallExpression")
            && node.node("callee").is_some_and(|callee| callee.is("MemberExpression"))
            && self.called_export(node).is_none()
    }

    fn without_non_validating_calls(&self, mut node: Node<'v>) -> Node<'v> {
        loop {
            let callee = node.node("callee").filter(|_| self.is_method_call(node));
            let inner = callee
                .filter(|callee| super::forms::is_non_validating_method(property_name(*callee).as_deref()))
                .and_then(|callee| callee.node("object"));
            match inner {
                Some(inner) => node = inner,
                None => return node,
            }
        }
    }

    fn call_leaf(&self, node: Node<'v>) -> Option<Leaf> {
        let called = self.called_export(node)?;
        let forms = &called.library.forms;
        let count = arguments(node).len();
        if let Some(FormLeaf::Call { display, no_arguments }) = forms.leaf(&called.name) {
            if !no_arguments || count == 0 {
                return Some(Leaf {
                    library: called.library,
                    display: (*display).to_string(),
                    cast: false,
                });
            }
        }
        let display = format!("{}.{}()", forms.namespaces.first().copied().unwrap_or(""), called.name);
        (forms.casts.contains(&called.name.as_str()) && count == 0).then_some(Leaf {
            library: called.library,
            display,
            cast: true,
        })
    }

    fn value_leaf(&self, node: Node<'v>) -> Option<Leaf> {
        let exported = self.export_of(node)?;
        match exported.library.forms.leaf(&exported.name) {
            Some(FormLeaf::Value(display)) => Some(Leaf {
                library: exported.library,
                display: (*display).to_string(),
                cast: false,
            }),
            _ => None,
        }
    }

    fn unvalidated_leaf(&self, node: Node<'v>, owner: Option<&'static SchemaLibrary>) -> Option<Leaf> {
        match node.kind() {
            "CallExpression" => self.call_leaf(node),
            "MemberExpression" | "Identifier" => self.value_leaf(node),
            _ => {
                let owner = owner?;
                let pattern = owner.forms.string_leaves?;
                let value = node
                    .text("value")
                    .filter(|_| node.is("Literal") && matches!(node.get("value"), Value::Text(..)))?;
                let display = serde_json::to_string(value.trim_matches(is_space)).unwrap_or_default();
                pattern.is_match(&value).then_some(Leaf {
                    library: owner,
                    display,
                    cast: false,
                })
            }
        }
    }

    fn container_children(&self, root: Node<'v>) -> Option<Vec<Node<'v>>> {
        let called = self
            .called_export(root)
            .filter(|called| called.library.forms.containers.contains(&called.name.as_str()))?;
        if called.library.forms.value_children.contains(&called.name.as_str()) {
            return Some(record_value(arguments(root).first().copied()));
        }
        Some(arguments(root))
    }

    fn element_children(&self, root: Node<'v>) -> Vec<Node<'v>> {
        if !self.is_method_call(root) {
            return Vec::new();
        }
        let Some(callee) = root.node("callee") else {
            return Vec::new();
        };
        let method = property_name(callee);
        let mode = method.and_then(|method| {
            self.chain_library(root)
                .and_then(|library| library.forms.element_method(&method))
        });
        match mode {
            Some(Element::Receiver) if arguments(root).is_empty() => callee.node("object").into_iter().collect(),
            Some(Element::Arguments) => arguments(root),
            _ => Vec::new(),
        }
    }

    fn nested_schemas(&self, root: Node<'v>, depth: usize, owner: Option<&'static SchemaLibrary>) -> Vec<Node<'v>> {
        if root.is("Identifier") {
            return if depth < MAX_ALIAS_DEPTH {
                constant_initializer(self.scopes, root).into_iter().collect()
            } else {
                Vec::new()
            };
        }
        if root.is("ArrayExpression") {
            let is_tuple = owner.is_none_or(|owner| owner.forms.string_leaves.is_none());
            return if is_tuple {
                root.list("elements").into_iter().flatten().collect()
            } else {
                Vec::new()
            };
        }
        self.container_children(root)
            .unwrap_or_else(|| self.element_children(root))
    }

    /// `unvalidatedRoot`: the first unchecked leaf found under a schema, breadth first.
    pub fn unvalidated_root(
        &self,
        expression: Option<Node<'v>>,
        owner: Option<&'static SchemaLibrary>,
    ) -> Option<Leaf> {
        let mut pending: Vec<(Node<'v>, usize)> = expression.into_iter().map(|node| (node, 0)).collect();
        let mut index = 0;
        while index < pending.len() {
            let (node, depth) = pending[index];
            index += 1;
            let root = self.without_non_validating_calls(node);
            if let Some(leaf) = self.unvalidated_leaf(root, owner) {
                return Some(leaf);
            }
            pending.extend(
                self.nested_schemas(root, depth, owner)
                    .into_iter()
                    .map(|child| (child, depth + 1)),
            );
        }
        None
    }

    fn is_loose_option(&self, call: Node<'v>, (index, key): (usize, &str)) -> bool {
        let argument = arguments(call)
            .get(index)
            .copied()
            .filter(|argument| argument.is("ObjectExpression"));
        let option = argument.and_then(|argument| {
            static_properties(argument).into_iter().find(|entry| {
                let entry_key = entry.node("key");
                entry_key.and_then(|key| key.name()).as_deref() == Some(key)
                    || entry_key.is_some_and(|entry_key| {
                        entry_key.is("Literal")
                            && entry_key.text("value").as_deref() == Some(key)
                            && matches!(entry_key.get("value"), Value::Text(..))
                    })
            })
        });
        let Some(option) = option.and_then(|entry| entry.node("value")) else {
            return false;
        };
        if option.is("Literal") {
            return option.get("value") == Value::Bool(true);
        }
        self.unvalidated_root(Some(option), None).is_some()
    }

    fn rest_arguments(call: Node<'v>, rest: &Rest) -> Vec<Option<Node<'v>>> {
        let all = arguments(call);
        match rest {
            Rest::At(index) => vec![all.get(*index).copied()],
            Rest::Tail => all
                .into_iter()
                .skip(1)
                .flat_map(|argument| {
                    if argument.is("ObjectExpression") {
                        record_value(Some(argument))
                    } else {
                        vec![argument]
                    }
                })
                .map(Some)
                .collect(),
        }
    }

    fn matches_loose_form(&self, call: Node<'v>, form: &LooseForm) -> bool {
        let first = arguments(call).first().copied();
        if let Some(first) = first.filter(|first| form.unless_false && first.is("Literal")) {
            return first.get("value") != Value::Bool(false);
        }
        if let Some(rest) = &form.rest {
            return Self::rest_arguments(call, rest)
                .into_iter()
                .any(|argument| self.unvalidated_root(argument, None).is_some());
        }
        form.option.is_none_or(|option| self.is_loose_option(call, option))
    }

    /// `looseForm`: the first form of the call's library that lets unknown keys through.
    pub fn loose_form(&self, call: Node<'v>) -> Option<(&'static LooseForm, &'static SchemaLibrary)> {
        let candidates: Vec<(&'static LooseForm, &'static SchemaLibrary)> =
            if let Some(called) = self.called_export(call) {
                called
                    .library
                    .forms
                    .loose
                    .iter()
                    .filter(|form| form.factory == Some(called.name.as_str()))
                    .map(|form| (form, called.library))
                    .collect()
            } else {
                let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
                let method = callee.and_then(property_name);
                let library = callee
                    .and_then(|callee| callee.node("object"))
                    .filter(|_| method.is_some())
                    .and_then(|object| self.chain_library(object));
                match library {
                    Some(library) => library
                        .forms
                        .loose
                        .iter()
                        .filter(|form| form.method == method.as_deref())
                        .map(|form| (form, library))
                        .collect(),
                    None => Vec::new(),
                }
            };
        candidates
            .into_iter()
            .find(|(form, _)| self.matches_loose_form(call, form))
    }
}
