//! `isParsedBySchema` of the preset's library helpers: whether a value reaches a parse call of an accepted
//! validation library, through assertions, `await`, variables and transform calls.
use super::schema_receivers::{Library, Receivers, has, is_schema_name, method_name_of};
use crate::typescript::rules::support::view::Node;

const PASS_THROUGH: [&str; 6] = [
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "AwaitExpression",
    "ChainExpression",
];

enum Targets<'v> {
    Parsed,
    Next(Vec<Node<'v>>),
}

impl<'v> Receivers<'_, 'v, '_> {
    fn is_method_on(&self, receiver: Node<'v>, method: &str, library: &Library) -> bool {
        let packages = &library.packages;
        has(&library.any_receiver, Some(method))
            || (has(&library.derived_receiver, Some(method))
                && (self.is_derived(Some(receiver), packages)
                    || self.looks_like_schema(receiver)
                    || self.has_library_type(receiver, packages)))
            || (has(&library.namespace, Some(method)) && self.is_namespace_receiver(receiver, packages))
    }

    pub fn is_member_parse(&self, member: Node<'v>, library: &Library) -> bool {
        let (Some(method), Some(object)) = (method_name_of(member), member.node("object")) else {
            return false;
        };
        self.is_method_on(object, &method, library)
    }

    fn is_factory_call(&self, call: Node<'v>, library: &Library) -> bool {
        let Some(callee) = call.node("callee") else {
            return false;
        };
        if callee.is("MemberExpression") {
            let object = callee.node("object");
            return has(&library.factories, method_name_of(callee).as_deref())
                && object.is_some_and(|object| self.is_namespace_receiver(object, &library.packages));
        }
        let binding = callee
            .is("Identifier")
            .then(|| self.library_binding(callee, &library.packages))
            .flatten();
        binding.is_some_and(|binding| has(&library.factories, binding.name.as_deref()))
    }

    fn is_bound_parse(&self, call: Node<'v>, library: &Library) -> bool {
        let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
            return false;
        };
        let object = callee.node("object").filter(|object| object.is("MemberExpression"));
        method_name_of(callee).as_deref() == Some("bind")
            && object.is_some_and(|object| self.is_member_parse(object, library))
    }

    fn is_callable_schema(&self, callee: Node<'v>, library: &Library) -> bool {
        let named = callee.name().is_some_and(|name| is_schema_name(&name));
        library.callable
            && (self.is_derived(self.initializer(callee), &library.packages) || (self.is_unresolved(callee) && named))
    }

    fn is_identifier_parse(&self, callee: Node<'v>, library: &Library) -> bool {
        if let Some(binding) = self.library_binding(callee, &library.packages) {
            return has(&library.imported, binding.name.as_deref());
        }
        let init = self.initializer(callee).filter(|init| init.is("CallExpression"));
        init.is_some_and(|init| self.is_factory_call(init, library) || self.is_bound_parse(init, library))
            || self
                .destructuring(callee)
                .is_some_and(|(receiver, method)| self.is_method_on(receiver, &method, library))
            || self.is_callable_schema(callee, library)
    }

    pub fn is_parse_call(&self, call: Node<'v>, libraries: &[Library]) -> bool {
        let Some(callee) = call.node("callee") else {
            return false;
        };
        libraries.iter().any(|library| match callee.kind() {
            "MemberExpression" => self.is_member_parse(callee, library),
            "Identifier" => self.is_identifier_parse(callee, library),
            "CallExpression" => self.is_factory_call(callee, library),
            _ => false,
        })
    }

    fn is_transform_call(&self, call: Node<'v>, libraries: &[Library]) -> bool {
        let Some(callee) = call.node("callee").filter(|callee| callee.is("Identifier")) else {
            return false;
        };
        libraries.iter().any(|library| {
            self.library_binding(callee, &library.packages)
                .is_some_and(|binding| has(&library.transform, binding.name.as_deref()))
        })
    }

    fn is_pipe_into(&self, call: Node<'v>, expression: Node<'v>, libraries: &[Library]) -> bool {
        let arguments = call.list("arguments");
        let callee = call
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("pipe"));
        callee
            && arguments.first().copied().flatten() == Some(expression)
            && arguments.iter().skip(1).flatten().any(|argument| {
                argument.is("MemberExpression")
                    && libraries.iter().any(|library| self.is_member_parse(*argument, library))
            })
    }

    fn flow_targets(&self, expression: Node<'v>, libraries: &[Library]) -> Targets<'v> {
        let Some(parent) = expression.parent() else {
            return Targets::Next(Vec::new());
        };
        if PASS_THROUGH.contains(&parent.kind()) {
            return Targets::Next(vec![parent]);
        }
        if parent.is("CallExpression") && is_argument_of(parent, expression) {
            if self.is_parse_call(parent, libraries) || self.is_pipe_into(parent, expression, libraries) {
                return Targets::Parsed;
            }
            return Targets::Next(if self.is_transform_call(parent, libraries) {
                vec![parent]
            } else {
                Vec::new()
            });
        }
        let id = parent.node("id").filter(|id| {
            parent.is("VariableDeclarator") && parent.node("init") == Some(expression) && id.is("Identifier")
        });
        let Some(id) = id else { return Targets::Next(Vec::new()) };
        let Some(symbol) = self.scopes.declared_named(id) else {
            return Targets::Next(Vec::new());
        };
        let uses = self
            .scopes
            .references(symbol)
            .into_iter()
            .map(|reference| reference.identifier);
        Targets::Next(
            uses.filter(|identifier| *identifier != id && is_flow_parent(*identifier))
                .collect(),
        )
    }

    /// `isParsedBySchema`.
    pub fn is_parsed_by_schema(&self, expression: Node<'v>, libraries: &[Library]) -> bool {
        let mut pending = vec![expression];
        let mut seen: Vec<Node> = Vec::new();
        let mut index = 0;
        while index < pending.len() {
            let node = pending[index];
            index += 1;
            if seen.contains(&node) {
                continue;
            }
            seen.push(node);
            match self.flow_targets(node, libraries) {
                Targets::Parsed => return true,
                Targets::Next(targets) => pending.extend(targets),
            }
        }
        false
    }
}

fn is_argument_of(call: Node, node: Node) -> bool {
    call.list("arguments")
        .into_iter()
        .flatten()
        .any(|argument| argument == node)
}

fn is_flow_parent(identifier: Node) -> bool {
    let Some(parent) = identifier.parent() else {
        return false;
    };
    PASS_THROUGH.contains(&parent.kind())
        || (parent.is("CallExpression") && is_argument_of(parent, identifier))
        || (parent.is("VariableDeclarator") && parent.node("init") == Some(identifier))
}
