//! CollectionIncompatibleType: an argument of `Collection.contains`, `Map.get` and the like whose type can never be
//! equal to the collection's type argument. Types are compared as Error Prone's TypeCompatibility compares them, after
//! capture conversion of the receiver: a wildcard becomes a fresh variable bounded by the wildcard and by the bound of
//! the type parameter it fills.
use super::Context;
use super::capture::Captures;
use super::compat::compatibility;
use super::javac_print::printed;
use super::shape::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::java::types::model::Bindings;
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

const NAME: &str = "CollectionIncompatibleType";
const FIRST_ORDER: [&str; 5] = [
    "java.util.Collection",
    "java.util.Dictionary",
    "java.util.Map",
    "java.util.Collections",
    "com.google.common.collect.Sets",
];
const COLLECTION: &str = "java.util.Collection";
const OBJ: &[&str] = &[OBJECT];

/// `MethodArgMatcher`: the class whose descendants it matches, the type argument, the method and its parameters.
const DIRECT: [(&str, usize, &str, &[&str]); 17] = [
    (COLLECTION, 0, "contains", OBJ),
    (COLLECTION, 0, "remove", OBJ),
    ("java.util.Deque", 0, "removeFirstOccurrence", OBJ),
    ("java.util.Deque", 0, "removeLastOccurrence", OBJ),
    ("java.util.Dictionary", 0, "get", OBJ),
    ("java.util.Dictionary", 0, "remove", OBJ),
    ("java.util.List", 0, "indexOf", OBJ),
    ("java.util.List", 0, "lastIndexOf", OBJ),
    ("java.util.Map", 0, "containsKey", OBJ),
    ("java.util.Map", 1, "containsValue", OBJ),
    ("java.util.Map", 0, "get", OBJ),
    ("java.util.Map", 0, "getOrDefault", &[OBJECT, OBJECT]),
    ("java.util.Map", 0, "remove", OBJ),
    ("java.util.Stack", 0, "search", OBJ),
    ("java.util.Vector", 0, "indexOf", &[OBJECT, "int"]),
    ("java.util.Vector", 0, "lastIndexOf", &[OBJECT, "int"]),
    ("java.util.Vector", 0, "removeElement", OBJ),
];
/// `TypeArgOfMethodArgMatcher`: methods of `Collection` taking a `Collection`.
const TYPE_ARG: [&str; 3] = ["containsAll", "removeAll", "retainAll"];
/// `BinopMatcher`: the collection type of both arguments, the class and the static method.
const STATIC: [(&str, &str, &str); 2] = [
    (COLLECTION, "java.util.Collections", "disjoint"),
    ("java.util.Set", "com.google.common.collect.Sets", "difference"),
];
const NAMES: [&str; 17] = [
    "contains",
    "remove",
    "removeFirstOccurrence",
    "removeLastOccurrence",
    "get",
    "indexOf",
    "lastIndexOf",
    "containsKey",
    "containsValue",
    "getOrDefault",
    "search",
    "removeElement",
    "containsAll",
    "removeAll",
    "retainAll",
    "disjoint",
    "difference",
];

/// The method a call or method reference names and the type of its receiver, as `getReceiverType` gives it.
struct Used {
    receiver: Type,
    method: String,
    is_static: bool,
    parameters: Vec<String>,
}

enum Message {
    Direct,
    TypeArg(Type),
    Binop,
}

struct Check<'c, 't> {
    context: &'c Context<'t>,
    printing: Resolver<'t>,
    node: Node<'t>,
    captures: Captures<'c, 't>,
}

impl<'t> Check<'_, 't> {
    fn used(&self) -> Option<Used> {
        let resolver = self.context.resolver;
        if self.node.kind() == "method_reference" {
            let (receiver, _) = self.printing.reference_owner(self.node)?;
            let taken = self.descriptor()?;
            let (_, _, method, _) = resolver.reference_method(self.node, &taken)?;
            return Some(Used {
                receiver,
                method: method.name.clone(),
                is_static: method.is_static,
                parameters: method.parameters.iter().map(Type::name).collect(),
            });
        }
        let resolved = resolver.resolve_call(self.node)?;
        let receiver = self.captures.call_receiver(&resolved)?;
        Some(Used {
            receiver,
            method: resolved.method.name.clone(),
            is_static: resolved.method.is_static,
            parameters: resolved.method.parameters.iter().map(Type::name).collect(),
        })
    }

    /// The parameter types of the function type a method reference stands for. When it is the argument of a generic
    /// method, the type parameters of that method that nothing else decides stand for their bounds, as javac infers them.
    fn descriptor(&self) -> Option<Vec<Type>> {
        let expected = self.printing.expected(self.node)?;
        let (parameters, _) = self.printing.function_type(&expected)?;
        let call = crate::engine::source::parent(self.node)
            .filter(|list| list.kind() == "argument_list")
            .and_then(crate::engine::source::parent);
        let Some(resolved) = call
            .filter(|call| call.kind() == "method_invocation")
            .and_then(|call| self.context.resolver.resolve_call(call))
        else {
            return Some(parameters);
        };
        let map: Bindings = resolved
            .method
            .type_parameters
            .iter()
            .cloned()
            .zip(resolved.method.type_bounds.iter().cloned())
            .collect();
        Some(parameters.iter().map(|kind| kind.substitute(&map)).collect())
    }

    fn descends(&self, used: &Used, owner: &str) -> bool {
        self.captures
            .class_of(&used.receiver)
            .is_some_and(|class| self.context.resolver.index.is_subtype(&class, owner))
    }

    fn source_tree(&self, at: usize) -> Option<Node<'t>> {
        match self.node.kind() {
            "method_reference" => Some(self.node),
            _ => arguments(self.node).get(at).copied(),
        }
    }

    fn direct(&self, used: &Used) -> Option<(Node<'t>, Type, Type, Message)> {
        for (owner, type_argument, name, parameters) in DIRECT {
            if used.is_static || used.method != name || used.parameters != parameters || !self.descends(used, owner) {
                continue;
            }
            let tree = self.source_tree(0);
            let source = match self.node.kind() {
                "method_reference" => self.descriptor().and_then(|parameters| parameters.into_iter().next()),
                _ => tree.and_then(|tree| self.printing.type_of(tree)),
            };
            let target = self.captures.type_argument(&used.receiver, owner, type_argument);
            if let (Some(tree), Some(source), Some(target)) = (tree, source, target) {
                return Some((tree, source, target, Message::Direct));
            }
        }
        None
    }

    fn type_arg(&self, used: &Used) -> Option<(Node<'t>, Type, Type, Message)> {
        if used.is_static
            || !TYPE_ARG.contains(&used.method.as_str())
            || used.parameters != [COLLECTION]
            || !self.descends(used, COLLECTION)
        {
            return None;
        }
        let tree = self.source_tree(0)?;
        let argument = match self.node.kind() {
            "method_reference" => match self.printing.expected(self.node)? {
                Type::Class(_, given) => given.into_iter().next()?,
                _ => return None,
            },
            _ => self.printing.type_of(tree)?,
        };
        let source = self.captures.type_argument(&argument, COLLECTION, 0)?;
        let target = self.captures.type_argument(&used.receiver, COLLECTION, 0)?;
        let shown = self.printing.type_of(tree).unwrap_or(argument);
        Some((tree, source, target, Message::TypeArg(shown)))
    }

    fn binop(&self, used: &Used) -> Option<(Node<'t>, Type, Type, Message)> {
        for (collection, class, name) in STATIC {
            if !used.is_static
                || used.method != name
                || self.captures.class_of(&used.receiver).as_deref() != Some(class)
            {
                continue;
            }
            let (first, second) = match self.node.kind() {
                "method_reference" => {
                    let parameters = self.descriptor()?;
                    (parameters.first().cloned(), parameters.get(1).cloned())
                }
                _ => {
                    let list = arguments(self.node);
                    (
                        list.first().and_then(|tree| self.printing.type_of(*tree)),
                        list.get(1).and_then(|tree| self.printing.type_of(*tree)),
                    )
                }
            };
            let tree = self.source_tree(0);
            let source = first.and_then(|kind| self.captures.type_argument(&kind, collection, 0));
            let target = second.and_then(|kind| self.captures.type_argument(&kind, collection, 0));
            if let (Some(tree), Some(source), Some(target)) = (tree, source, target) {
                return Some((tree, source, target, Message::Binop));
            }
        }
        None
    }

    fn run(&self) {
        let Some(used) = self.used() else { return };
        if !FIRST_ORDER.iter().any(|owner| self.descends(&used, owner)) {
            return;
        }
        let Some((tree, source, target, kind)) = self
            .direct(&used)
            .or_else(|| self.type_arg(&used))
            .or_else(|| self.binop(&used))
        else {
            return;
        };
        let (upper_target, upper_source) = (self.captures.upper(&target), self.captures.upper(&source));
        if !self.captures.known(&upper_target) || !self.captures.known(&upper_source) {
            return;
        }
        // An anonymous class is final and extends only what it names, so it casts to a type only when that type is a
        // supertype of the named one; javac prints no name for it.
        let anonymous = matches!(kind, Message::Direct)
            && tree.kind() == "object_creation_expression"
            && crate::engine::source::children(tree)
                .iter()
                .any(|part| part.kind() == "class_body");
        let report = if anonymous {
            let index = self.context.resolver.index;
            let outside = match (&upper_source, &upper_target) {
                (Type::Class(named, _), Type::Class(wanted, _)) => !index.is_subtype(named, wanted),
                (_, Type::Array(_)) => true,
                _ => false,
            };
            outside.then(|| super::compat::Report {
                lhs: upper_target.clone(),
                rhs: upper_source.clone(),
                extra: "",
            })
        } else {
            compatibility(self.context, &upper_target, &upper_source, &[], &[])
        };
        let Some(report) = report else { return };
        let (mut source_name, mut target_name) = (self.captures.pretty(&source), self.captures.pretty(&target));
        if anonymous {
            source_name.clear();
        } else if source_name == target_name {
            source_name = self.captures.shown(&source);
            target_name = self.captures.shown(&target);
        }
        let argument = printed(self.context.file, tree);
        let message = match kind {
            Message::Direct => format!(
                "Argument '{argument}' should not be passed to this method; its type {source_name} is not compatible with its collection's type argument {target_name}"
            ),
            Message::TypeArg(whole) => format!(
                "Argument '{argument}' should not be passed to this method; its type {} has a type argument {source_name} that is not compatible with its collection's type argument {target_name}",
                self.captures.pretty(&whole)
            ),
            Message::Binop => format!(
                "Argument '{argument}' should not be passed to this method; its type {source_name} is not compatible with {target_name}"
            ),
        };
        let message = format!("{message}{}", report.extra);
        self.context
            .report_fixed(NAME, self.node, preferred(self.node), &message, &[]);
    }
}

pub fn collection_incompatible_type(context: &Context, node: Node) {
    let name = match node.tag() {
        "method_invocation" => node.child_by_field_name("name").map(|name| context.text(name)),
        "method_reference" => crate::engine::source::children(node)
            .last()
            .map(|name| context.text(*name)),
        _ => None,
    };
    if !name.is_some_and(|name| NAMES.contains(&name)) {
        return;
    }
    if node.kind() == "method_invocation" {
        let Some(resolved) = context.resolver.resolve_call(node) else {
            return;
        };
        let parameters: Vec<String> = resolved.method.parameters.iter().map(Type::name).collect();
        let method = resolved.method.name.as_str();
        let listed = match resolved.method.is_static {
            true => STATIC.iter().any(|(_, _, name)| *name == method),
            false => {
                DIRECT
                    .iter()
                    .any(|(_, _, name, listed)| *name == method && parameters == *listed)
                    || (TYPE_ARG.contains(&method) && parameters == [COLLECTION])
            }
        };
        if !listed {
            return;
        }
    }
    let check = Check {
        context,
        printing: context.resolver.printing(),
        node,
        captures: Captures {
            context,
            node,
            captured: Default::default(),
        },
    };
    check.run();
}
