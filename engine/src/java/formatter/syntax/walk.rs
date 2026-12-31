use super::{Catch, Constant, Method, Modifiers, Node, NodeKind, TypeDeclaration, Variable};

type Found<'n, 't> = Vec<&'n Node<'t>>;

fn variable<'n, 't>(declared: &'n Variable<'t>, found: &mut Found<'n, 't>) {
    found.extend(&declared.modifiers.annotations);
    found.extend(declared.of_type.as_deref());
    found.extend(declared.receiver.as_deref());
    found.extend(declared.value.as_deref());
}

fn constant<'n, 't>(declared: &'n Constant<'t>, found: &mut Found<'n, 't>) {
    found.extend(
        declared
            .annotations
            .iter()
            .chain(&declared.arguments)
            .chain(declared.body.iter().flatten()),
    );
}

fn type_declaration<'n, 't>(declared: &'n TypeDeclaration<'t>, found: &mut Found<'n, 't>) {
    let Modifiers { annotations, .. } = &declared.modifiers;
    found.extend(
        annotations
            .iter()
            .chain(&declared.parameters)
            .chain(&declared.components),
    );
    found.extend(declared.superclass.as_deref());
    found.extend(
        declared
            .interfaces
            .iter()
            .chain(&declared.permits)
            .chain(&declared.members),
    );
    declared.constants.iter().for_each(|declared| constant(declared, found));
}

fn method<'n, 't>(declared: &'n Method<'t>, found: &mut Found<'n, 't>) {
    found.extend(declared.modifiers.annotations.iter().chain(&declared.type_parameters));
    found.extend(
        declared
            .returns
            .as_deref()
            .into_iter()
            .chain(declared.receiver.as_deref()),
    );
    found.extend(declared.parameters.iter().chain(&declared.throws));
    found.extend(declared.default.as_deref());
    found.extend(declared.body.iter().flatten());
}

fn expression<'n, 't>(node: &'n Node<'t>, found: &mut Found<'n, 't>) {
    match &node.kind {
        NodeKind::Call {
            on, types, arguments, ..
        } => {
            found.extend(on.as_deref().into_iter().chain(types).chain(arguments));
        }
        NodeKind::New {
            outer,
            types,
            annotations,
            of_type,
            arguments,
            body,
        } => {
            found.extend(
                outer
                    .as_deref()
                    .into_iter()
                    .chain(types)
                    .chain(annotations)
                    .chain([&**of_type]),
            );
            found.extend(arguments.iter().chain(body.iter().flatten()));
        }
        NodeKind::NewArray {
            of_type,
            annotations,
            sizes,
            values,
        } => {
            found.extend(
                of_type
                    .as_deref()
                    .into_iter()
                    .chain(annotations.iter().flatten())
                    .chain(sizes),
            );
            found.extend(values.iter().flatten());
        }
        NodeKind::Lambda {
            parameters: nodes,
            body: last,
        } => found.extend(nodes.iter().chain([&**last])),
        NodeKind::Reference {
            on: first,
            types: nodes,
            ..
        }
        | NodeKind::Annotation(first, nodes)
        | NodeKind::RecordPattern(first, nodes)
        | NodeKind::Generic(first, nodes) => found.extend([&**first].into_iter().chain(nodes)),
        NodeKind::Annotated(nodes, last) | NodeKind::Package(nodes, last) => {
            found.extend(nodes.iter().chain([&**last]))
        }
        NodeKind::Conditional(first, second, third) | NodeKind::ForEach(first, second, third) => {
            found.extend([&**first, second, third]);
        }
        NodeKind::Switch(on, cases) => {
            found.push(on);
            for case in cases {
                found.extend(case.labels.iter().chain(case.guard.as_deref()).chain(&case.body));
            }
        }
        _ => statement(node, found),
    }
}

fn statement<'n, 't>(node: &'n Node<'t>, found: &mut Found<'n, 't>) {
    match &node.kind {
        NodeKind::Return(value) => found.extend(value.as_deref()),
        NodeKind::Assert(first, last) => found.extend([&**first].into_iter().chain(last.as_deref())),
        NodeKind::If(first, second, last) => found.extend([&**first, second].into_iter().chain(last.as_deref())),
        NodeKind::For {
            init,
            condition,
            update,
            body,
        } => {
            found.extend(init.iter().chain(condition.as_deref()).chain(update).chain([&**body]));
        }
        NodeKind::Try {
            resources,
            body,
            catches,
            finally,
        } => {
            found.extend(resources.iter().chain([&**body]).chain(finally.as_deref()));
            for Catch { parameter, body } in catches {
                found.extend([parameter, body]);
            }
        }
        NodeKind::Block { statements: nodes, .. } | NodeKind::Intersection(nodes) | NodeKind::Union(nodes) => {
            found.extend(nodes);
        }
        NodeKind::TypeParameter {
            annotations, bounds, ..
        } => found.extend(annotations.iter().chain(bounds)),
        NodeKind::Module {
            annotations,
            name,
            directives,
        } => {
            found.extend(annotations.iter().chain([&**name]));
            for directive in directives {
                found.extend([&*directive.name].into_iter().chain(&directive.items));
            }
        }
        NodeKind::File {
            package,
            imports,
            types,
            module,
        } => {
            found.extend(
                package
                    .as_deref()
                    .into_iter()
                    .chain(imports)
                    .chain(types)
                    .chain(module.as_deref()),
            );
        }
        _ => {}
    }
}

fn children<'n, 't>(node: &'n Node<'t>, found: &mut Found<'n, 't>) {
    match &node.kind {
        NodeKind::Binding(declared) | NodeKind::Variable(declared) => variable(declared, found),
        NodeKind::Method(declared) => method(declared, found),
        NodeKind::Type(declared) => type_declaration(declared, found),
        NodeKind::Select(only, _)
        | NodeKind::Unary(_, only)
        | NodeKind::Postfix(_, only)
        | NodeKind::Parenthesized(only)
        | NodeKind::Array(only)
        | NodeKind::Wildcard(Some((_, only)))
        | NodeKind::Expression(only)
        | NodeKind::Throw(only)
        | NodeKind::Yield(only)
        | NodeKind::Labeled(_, only)
        | NodeKind::Import(only) => found.push(only),
        NodeKind::Index(first, last)
        | NodeKind::Binary(_, first, last)
        | NodeKind::Assign(_, first, last)
        | NodeKind::InstanceOf(first, last)
        | NodeKind::Cast(first, last)
        | NodeKind::While(first, last)
        | NodeKind::Do(first, last)
        | NodeKind::Synchronized(first, last) => found.extend([&**first, last]),
        _ => expression(node, found),
    }
}

/// A node and all nodes in it, each with the place of its parent; the root is its own parent.
pub fn flattened<'n, 't>(root: &'n Node<'t>) -> Vec<(&'n Node<'t>, usize)> {
    let mut nodes = vec![(root, 0)];
    let mut found = Vec::new();
    let mut at = 0;
    while at < nodes.len() {
        children(nodes[at].0, &mut found);
        nodes.extend(found.drain(..).map(|child| (child, at)));
        at += 1;
    }
    nodes
}
