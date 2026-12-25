//! `no-overlapping-typescript-programs`: a second TypeScript program built while the first is still read. Ported
//! from `no-overlapping-typescript-programs.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const RULE: &str = "no-overlapping-typescript-programs";
const MESSAGE: &str = "This builds a second TypeScript program while the first one (or its type checker) is still read after this point. The first program, its syntax trees, binder symbols and checker caches cannot be collected, so the process needs room for both at once. Read what you need from the first program before building the second, or build each in its own function that returns plain data.";
const BUILDERS: [&str; 4] = [
    "createProgram",
    "createWatchProgram",
    "createLanguageService",
    "createSemanticDiagnosticsBuilderProgram",
];

struct Build<'s> {
    owner: Option<Node<'s>>,
    variables: Vec<SymbolId>,
}

fn imported_from<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    if !node.is("Identifier") {
        return None;
    }
    let definition = defs(scopes, node).into_iter().next()?;
    let declaration = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))?;
    let from_typescript = declaration
        .node("source")
        .and_then(|source| source.text("value"))
        .as_deref()
        == Some("typescript");
    (definition.kind == DefKind::ImportBinding && from_typescript).then_some(definition.node)
}

fn is_build<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> bool {
    let Some(callee) = call.node("callee") else {
        return false;
    };
    if callee.is("MemberExpression") {
        let named = callee
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| BUILDERS.contains(&name.as_ref()));
        let owner = callee.node("object").and_then(|object| imported_from(scopes, object));
        return named
            && owner.is_some_and(|owner| owner.is("ImportNamespaceSpecifier") || owner.is("ImportDefaultSpecifier"));
    }
    imported_from(scopes, callee).is_some_and(|specifier| {
        specifier.is("ImportSpecifier")
            && specifier
                .node("imported")
                .and_then(|imported| imported.name())
                .is_some_and(|name| BUILDERS.contains(&name.as_ref()))
    })
}

fn bound_variable<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<SymbolId> {
    let outer = node.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    let id = outer.node("id").filter(|id| id.is("Identifier"))?;
    variable_of(scopes, id)
}

fn outermost(node: Node) -> Node {
    let mut current = node;
    while let Some(parent) = current.parent() {
        let inner = match parent.kind() {
            "AwaitExpression" => parent.node("argument"),
            "TSAsExpression" | "TSNonNullExpression" => parent.node("expression"),
            _ => None,
        };
        if inner != Some(current) {
            break;
        }
        current = parent;
    }
    current
}

fn is_read(reference: &Reference) -> bool {
    reference.read || reference.as_type
}

fn checker_variables<'s>(scopes: &Scopes<'_, 's>, program: SymbolId) -> Vec<SymbolId> {
    scopes
        .references_with_types(program)
        .iter()
        .filter_map(|reference| {
            let member = reference
                .identifier
                .parent()
                .filter(|member| member.is("MemberExpression"))?;
            let call = member.parent().filter(|call| call.is("CallExpression"))?;
            let named =
                member.node("property").and_then(|property| property.name()).as_deref() == Some("getTypeChecker");
            if named { bound_variable(scopes, call) } else { None }
        })
        .collect()
}

fn is_initial(scopes: &Scopes, symbol: SymbolId, reference: &Reference) -> bool {
    scopes.defs(symbol).iter().any(|definition| {
        let declaration = definition
            .node
            .parent()
            .and_then(|declaration| declaration.parent().map(|statement| (declaration, statement)));
        let loops = declaration.is_some_and(|(declaration, statement)| {
            matches!(statement.kind(), "ForInStatement" | "ForOfStatement")
                && statement.node("left") == Some(declaration)
        });
        definition.kind == DefKind::Variable
            && definition.name == reference.identifier
            && (definition.node.get("init") != crate::typescript::rules::support::view::Value::Null || loops)
    })
}

fn released_at(scopes: &Scopes, symbol: SymbolId, references: &[Reference], call: Node) -> u32 {
    references
        .iter()
        .filter(|reference| reference.write && !is_initial(scopes, symbol, reference))
        .filter_map(|reference| reference.identifier.parent())
        .filter(|write| write.end() >= call.end())
        .map(|write| write.start())
        .min()
        .unwrap_or(u32::MAX)
}

fn read_after(scopes: &Scopes, build: &Build, call: Node) -> bool {
    build.variables.iter().any(|variable| {
        let references = scopes.references_with_types(*variable);
        let released = released_at(scopes, *variable, &references, call);
        references.iter().any(|reference| {
            is_read(reference) && reference.identifier.start() > call.end() && reference.identifier.start() < released
        })
    })
}

pub fn no_overlapping_typescript_programs(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut builds: Vec<Build> = Vec::new();
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        if !is_build(scopes, call) {
            continue;
        }
        let owner = call.ancestors().find(|ancestor| {
            matches!(
                ancestor.kind(),
                "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
            )
        });
        if builds
            .iter()
            .any(|build| build.owner == owner && read_after(scopes, build, call))
        {
            found.push(call);
        }
        if let Some(program) = bound_variable(scopes, outermost(call)) {
            let mut variables = vec![program];
            variables.extend(checker_variables(scopes, program));
            builds.push(Build { owner, variables });
        }
    }
    for call in found {
        context.report_range(RULE, call.start(), Some(call.end()), MESSAGE.to_string());
    }
}
