//! Where targets are called, rendered or handed on, file by file.
use super::imports::{ImportedNames, imported_names, symbols_ahead};
use super::outside::{note_element_reads, note_typed_targets};
use super::paths;
use super::resolve::{name_of_declaration, referenced_symbol, target_of, target_of_symbol};
use super::syntax::{
    Passes, called_name, is_string_literal_like, is_wrapper_call, jsx_passes, object_passes, text, unwrap_expression,
    written,
};
use super::targets::wrapped_reference;
use super::uses::Uses;
use super::{Analysis, Reference, declared};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as K;
use crate::typescript::types::tables::symbol_flags;
use rustc_hash::FxHashSet;

struct State<'f> {
    path: &'f str,
    table: &'f NodeTable,
    role: String,
    package_dir: Option<String>,
    /// The names of all targets.
    targets: &'f FxHashSet<String>,
    /// What this file calls the targets it imports.
    names: FxHashSet<String>,
    namespaces: FxHashSet<String>,
    consumed: FxHashSet<u32>,
    uses: Uses<'f>,
}

impl State<'_> {
    fn names_target(&self, name: &str) -> bool {
        self.names.contains(name) || self.targets.contains(name)
    }

    /// Whether a member access starts at an imported namespace.
    fn is_in_namespace(&self, access: u32) -> bool {
        if self.namespaces.is_empty() {
            return false;
        }
        let root = leftmost(self.table, access);
        self.table.kind(root) == K::IDENTIFIER && self.namespaces.contains(&*written(self.table, root))
    }
}

fn is_type_node(kind: u32) -> bool {
    (K::FIRST_TYPE_NODE..=K::LAST_TYPE_NODE).contains(&kind)
        || matches!(
            kind,
            K::ANY_KEYWORD
                | K::UNKNOWN_KEYWORD
                | K::NUMBER_KEYWORD
                | K::BIG_INT_KEYWORD
                | K::OBJECT_KEYWORD
                | K::BOOLEAN_KEYWORD
                | K::STRING_KEYWORD
                | K::SYMBOL_KEYWORD
                | K::VOID_KEYWORD
                | K::UNDEFINED_KEYWORD
                | K::NEVER_KEYWORD
                | K::INTRINSIC_KEYWORD
                | K::EXPRESSION_WITH_TYPE_ARGUMENTS
        )
}

fn is_skipped_subtree(kind: u32) -> bool {
    matches!(
        kind,
        K::IMPORT_DECLARATION
            | K::EXPORT_DECLARATION
            | K::IMPORT_EQUALS_DECLARATION
            | K::INTERFACE_DECLARATION
            | K::TYPE_ALIAS_DECLARATION
            | K::JSX_CLOSING_ELEMENT
    ) || is_type_node(kind)
}

fn record(analysis: &mut Analysis, target: usize, state: &State, kind: &'static str, passes: Option<Passes>) {
    analysis.registry.targets[target].refs.push(Reference {
        kind,
        passes,
        role: state.role.clone(),
        package_dir: state.package_dir.clone(),
    });
}

fn leftmost(table: &NodeTable, mut node: u32) -> u32 {
    while table.kind(node) == K::PROPERTY_ACCESS_EXPRESSION {
        match table.child(node, "expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn may_be_target(state: &State, node: u32) -> bool {
    let table = state.table;
    match table.kind(node) {
        K::IDENTIFIER => state.names_target(&written(table, node)),
        K::PROPERTY_ACCESS_EXPRESSION => {
            table
                .child(node, "name")
                .is_some_and(|name| state.names_target(&written(table, name)))
                || state.is_in_namespace(node)
        }
        _ => false,
    }
}

/// The same for the name of a type query, `Part` or `parts.Part`.
fn may_be_typed_target(state: &State, name: u32) -> bool {
    let text_of = |node: Option<u32>| node.map(|node| text(state.table, node));
    if state.table.kind(name) == K::QUALIFIED_NAME {
        return text_of(state.table.child(name, "right")).is_some_and(|name| state.names_target(&name))
            || text_of(state.table.child(name, "left")).is_some_and(|name| state.namespaces.contains(&name));
    }
    state.names_target(&text(state.table, name))
}

fn referenced_component(analysis: &mut Analysis, state: &State, node: Option<u32>) -> Result<Option<usize>, String> {
    let Some(node) =
        node.filter(|node| matches!(state.table.kind(*node), K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION))
    else {
        return Ok(None);
    };
    if !may_be_target(state, node) {
        return Ok(None);
    }
    let target = target_of(analysis, state.path, state.table, node)?;
    Ok(target.filter(|target| analysis.registry.targets[*target].kind == "component"))
}

fn consume(state: &mut State, node: u32) {
    state.consumed.insert(node);
    if state.table.kind(node) == K::PROPERTY_ACCESS_EXPRESSION {
        state.consumed.extend(state.table.child(node, "name"));
    }
}

fn escape_module(analysis: &mut Analysis, state: &State, module: Option<&Symbol>) -> Result<(), String> {
    let Some(module) = module else { return Ok(()) };
    for symbol in analysis.session.exports_of(module)?.iter() {
        let resolved = analysis.session.resolved(Some(symbol.clone()))?;
        if let Some(target) = target_of_symbol(analysis, resolved.as_deref()) {
            record(analysis, target, state, "escape", None);
        }
    }
    Ok(())
}

fn escape_files(analysis: &mut Analysis, state: &State, matches: impl Fn(&str) -> bool) -> Result<(), String> {
    for file in analysis.files.clone().into_iter().filter(|file| matches(file)) {
        let module = analysis.session.symbol_of(&file, ROOT)?;
        escape_module(analysis, state, module.as_deref())?;
    }
    Ok(())
}

fn is_import_meta_glob(table: &NodeTable, callee: u32) -> bool {
    table.kind(callee) == K::PROPERTY_ACCESS_EXPRESSION
        && table
            .child(callee, "expression")
            .is_some_and(|expression| table.kind(expression) == K::META_PROPERTY)
        && table
            .child(callee, "name")
            .is_some_and(|name| matches!(&*written(table, name), "glob" | "globEager"))
}

fn is_module_load(table: &NodeTable, callee: u32) -> bool {
    table.kind(callee) == K::IMPORT_KEYWORD
        || (table.kind(callee) == K::IDENTIFIER && written(table, callee) == "require")
        || is_import_meta_glob(table, callee)
}

fn handle_module_load(analysis: &mut Analysis, state: &State, call: u32, callee: u32) -> Result<(), String> {
    let table = state.table;
    let specifier = table.listed(call, "arguments").first().copied();
    let directory = paths::dirname(state.path);
    if is_import_meta_glob(table, callee) {
        let texts: Vec<String> = match specifier {
            Some(argument) if is_string_literal_like(table, argument) => vec![text(table, argument)],
            Some(argument) if table.kind(argument) == K::ARRAY_LITERAL_EXPRESSION => table
                .listed(argument, "elements")
                .into_iter()
                .filter(|element| is_string_literal_like(table, *element))
                .map(|element| text(table, element))
                .collect(),
            _ => Vec::new(),
        };
        let patterns: Vec<String> = texts
            .iter()
            .filter(|pattern| pattern.starts_with('.'))
            .flat_map(|pattern| paths::alternatives(pattern))
            .map(|pattern| paths::join(directory, &pattern))
            .collect();
        if let Some(unsupported) = patterns.iter().find(|pattern| !paths::glob_is_supported(pattern)) {
            return Err(format!("the glob {unsupported} uses syntax the engine does not match"));
        }
        return escape_files(analysis, state, |file| {
            patterns.iter().any(|pattern| paths::glob_matches(pattern, file))
        });
    }
    match specifier {
        Some(template) if table.kind(template) == K::TEMPLATE_EXPRESSION => {
            let prefix = table.child(template, "head").map_or_default(|head| text(table, head));
            if prefix.starts_with('.') {
                let directory = paths::join(directory, &prefix);
                escape_files(analysis, state, |file| file.starts_with(&directory))?;
            }
        }
        Some(literal) if is_string_literal_like(table, literal) => {
            let module = analysis.session.symbol_of(state.path, literal)?;
            escape_module(analysis, state, module.as_deref())?;
        }
        _ => {}
    }
    Ok(())
}

fn factory_passes(table: &NodeTable, call: u32) -> Passes {
    let arguments = table.listed(call, "arguments");
    if arguments
        .iter()
        .any(|argument| table.kind(*argument) == K::SPREAD_ELEMENT)
    {
        return Passes::everything();
    }
    let mut passes = match arguments.get(1) {
        Some(props) if table.kind(*props) != K::NULL_KEYWORD => object_passes(table, *props),
        _ => Passes::default(),
    };
    if arguments.len() > 2 {
        passes.add("children");
    }
    passes
}

fn handle_element_call(analysis: &mut Analysis, state: &mut State, call: u32, name: &str) -> Result<(), String> {
    let table = state.table;
    if name == "cloneElement" {
        let reference = Reference {
            kind: "call",
            passes: Some(factory_passes(table, call)),
            role: state.role.clone(),
            package_dir: state.package_dir.clone(),
        };
        analysis.registry.cloned.push(reference);
        return Ok(());
    }
    let kind = table
        .listed(call, "arguments")
        .first()
        .map(|first| unwrap_expression(table, *first));
    let Some(target) = referenced_component(analysis, state, kind)? else {
        return Ok(());
    };
    consume(state, kind.expect("referenced"));
    record(analysis, target, state, "call", Some(factory_passes(table, call)));
    if state.role == "production" {
        analysis.registry.outside.elements.place_made(target);
    }
    Ok(())
}

fn options_passes(table: &NodeTable, call: u32, index: usize) -> Passes {
    let arguments = table.listed(call, "arguments");
    let leading = &arguments[..arguments.len().min(index + 1)];
    if leading
        .iter()
        .any(|argument| table.kind(*argument) == K::SPREAD_ELEMENT)
    {
        return Passes::everything();
    }
    leading
        .get(index)
        .map_or_else(Passes::default, |options| object_passes(table, *options))
}

fn handle_call(analysis: &mut Analysis, state: &mut State, call: u32) -> Result<(), String> {
    let table = state.table;
    let Some(expression) = table.child(call, "expression") else {
        return Ok(());
    };
    let callee = unwrap_expression(table, expression);
    let name = called_name(table, callee);
    if is_module_load(table, callee) {
        handle_module_load(analysis, state, call, callee)?;
    } else if let Some(name) =
        name.filter(|name| matches!(&**name, "createElement" | "jsx" | "jsxs" | "jsxDEV" | "cloneElement"))
    {
        handle_element_call(analysis, state, call, &name)?;
    } else if may_be_target(state, callee)
        && let Some(target) = target_of(analysis, state.path, table, callee)?
    {
        consume(state, callee);
        let found = &analysis.registry.targets[target];
        let passes = if found.kind == "function" {
            options_passes(table, call, found.index)
        } else {
            Passes::everything()
        };
        record(analysis, target, state, "call", Some(passes));
    }
    if is_wrapper_call(table, call) {
        let aliased = table
            .parent(call)
            .is_some_and(|parent| matches!(table.kind(parent), K::VARIABLE_DECLARATION | K::EXPORT_ASSIGNMENT));
        if let Some(reference) = wrapped_reference(table, call).filter(|_| aliased) {
            consume(state, reference);
        }
    }
    Ok(())
}

fn handle_default_props(analysis: &mut Analysis, state: &State, assignment: u32) -> Result<(), String> {
    let table = state.table;
    let (Some(left), Some(operator), Some(right)) = (
        table.child(assignment, "left"),
        table.child(assignment, "operatorToken"),
        table.child(assignment, "right"),
    ) else {
        return Ok(());
    };
    let is_defaults = table.kind(operator) == K::EQUALS_TOKEN
        && table.kind(left) == K::PROPERTY_ACCESS_EXPRESSION
        && table
            .child(left, "name")
            .is_some_and(|name| written(table, name) == "defaultProps");
    if !is_defaults {
        return Ok(());
    }
    if let Some(target) = referenced_component(analysis, state, table.child(left, "expression"))? {
        record(analysis, target, state, "defaults", Some(object_passes(table, right)));
    }
    Ok(())
}

/// `name.member`, unless the member hands the function on (`call`, `apply`, `bind`).
fn is_benign_access(table: &NodeTable, identifier: u32) -> bool {
    table.parent(identifier).is_some_and(|parent| {
        table.kind(parent) == K::PROPERTY_ACCESS_EXPRESSION
            && table.child(parent, "expression") == Some(identifier)
            && !table
                .child(parent, "name")
                .is_some_and(|name| matches!(&*written(table, name), "call" | "apply" | "bind"))
    })
}

fn is_declaration_name(
    analysis: &mut Analysis,
    state: &State,
    symbol: Option<&Symbol>,
    identifier: u32,
) -> Result<bool, String> {
    let own = state.table.handle(identifier, state.path);
    for declaration in symbol.map_or_default(|symbol| symbol.declarations.clone()) {
        let (table, index) = declared(analysis, &declaration)?;
        let (_, _, path) = crate::typescript::types::nodes::parse_handle(&declaration).expect("handle");
        if name_of_declaration(&table, index)?.is_some_and(|name| table.handle(name, path) == own) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn handle_identifier(analysis: &mut Analysis, state: &State, identifier: u32) -> Result<(), String> {
    let table = state.table;
    let parent = table.parent(identifier);
    if state.consumed.contains(&identifier) || parent.is_some_and(|parent| table.kind(parent) == K::EXPORT_ASSIGNMENT) {
        return Ok(());
    }
    let name = written(table, identifier);
    if state.namespaces.contains(&*name)
        && !is_benign_access(table, identifier)
        && parent.is_none_or(|parent| table.kind(parent) != K::NAMESPACE_IMPORT)
    {
        let symbol = referenced_symbol(analysis, state.path, table, identifier)?;
        if let Some(module) = symbol.filter(|symbol| symbol.flags & symbol_flags::VALUE_MODULE != 0) {
            escape_module(analysis, state, Some(&module))?;
        }
    }
    let member_of = parent.filter(|parent| {
        table.kind(*parent) == K::PROPERTY_ACCESS_EXPRESSION && table.child(*parent, "name") == Some(identifier)
    });
    let via_namespace = member_of.is_some_and(|parent| state.is_in_namespace(parent));
    if !(state.names_target(&name) || via_namespace) {
        return Ok(());
    }
    let symbol = referenced_symbol(analysis, state.path, table, identifier)?;
    let Some(target) = target_of_symbol(analysis, symbol.as_deref()) else {
        return Ok(());
    };
    if is_declaration_name(analysis, state, symbol.as_deref(), identifier)? || is_benign_access(table, identifier) {
        return Ok(());
    }
    record(analysis, target, state, "escape", None);
    Ok(())
}

fn visit(analysis: &mut Analysis, state: &mut State, node: u32) -> Result<(), String> {
    match state.table.kind(node) {
        K::JSX_OPENING_ELEMENT | K::JSX_SELF_CLOSING_ELEMENT => {
            let tag = state.table.child(node, "tagName");
            if analysis.registry.outside.sample.is_none() {
                let whole = if state.table.kind(node) == K::JSX_OPENING_ELEMENT {
                    state.table.parent(node).unwrap_or(node)
                } else {
                    node
                };
                analysis.registry.outside.sample = Some(state.table.handle(whole, state.path));
            }
            if let Some(target) = referenced_component(analysis, state, tag)? {
                consume(state, tag.expect("referenced"));
                record(analysis, target, state, "call", Some(jsx_passes(state.table, node)));
                if state.role == "production" {
                    analysis
                        .registry
                        .outside
                        .elements
                        .place(target, state.path, &state.uses, node);
                }
            }
            Ok(())
        }
        K::CALL_EXPRESSION => handle_call(analysis, state, node),
        K::BINARY_EXPRESSION => handle_default_props(analysis, state, node),
        K::IDENTIFIER => handle_identifier(analysis, state, node),
        _ => Ok(()),
    }
}

/// Whether an identifier may stand for a target or a namespace. The names of all others are not looked at again.
fn may_name_target(state: &State, identifier: u32) -> bool {
    let table = state.table;
    let name = written(table, identifier);
    state.names_target(&name)
        || state.namespaces.contains(&*name)
        || table
            .parent(identifier)
            .is_some_and(|parent| table.kind(parent) == K::PROPERTY_ACCESS_EXPRESSION && state.is_in_namespace(parent))
}

fn is_shorthand(table: &NodeTable, identifier: u32) -> bool {
    table.parent(identifier).is_some_and(|parent| {
        table.kind(parent) == K::SHORTHAND_PROPERTY_ASSIGNMENT && table.child(parent, "name") == Some(identifier)
    })
}

pub fn walked(table: &NodeTable) -> Vec<u32> {
    let mut nodes = Vec::new();
    let mut pending = vec![ROOT];
    while let Some(node) = pending.pop() {
        nodes.push(node);
        if !is_skipped_subtree(table.kind(node)) {
            let first = pending.len();
            pending.extend(table.children(node));
            pending[first..].reverse();
        }
    }
    nodes
}

/// The identifiers that may name a target, in the order of `nodes`, with their symbols asked for in one go.
fn named_ahead(analysis: &mut Analysis, state: &State, nodes: &[u32]) -> Vec<u32> {
    let table = state.table;
    let identifiers = nodes.iter().copied().filter(|node| table.kind(*node) == K::IDENTIFIER);
    let named: Vec<u32> = identifiers.filter(|node| may_name_target(state, *node)).collect();
    let asked: Vec<u32> = named
        .iter()
        .copied()
        .filter(|node| !is_shorthand(table, *node))
        .collect();
    symbols_ahead(analysis, state.path, &asked);
    named
}

pub fn collect(analysis: &mut Analysis) -> Result<(), String> {
    let targets = std::mem::take(&mut analysis.registry.names);
    for path in analysis.files.clone() {
        let info = &analysis.input.files[&path];
        let (role, package_dir) = (info.role.clone(), info.package_dir.clone());
        let table = analysis.table(&path)?;
        let ImportedNames {
            targets: names,
            namespaces,
        } = imported_names(analysis, &path, &table)?;
        let nodes = walked(&table);
        let uses = Uses::new(&table, &nodes);
        let mut state = State {
            path: &path,
            table: &table,
            role,
            package_dir,
            targets: &targets,
            names,
            namespaces,
            consumed: FxHashSet::default(),
            uses,
        };
        let mut named = named_ahead(analysis, &state, &nodes).into_iter().peekable();
        for node in nodes.iter().copied() {
            if table.kind(node) != K::IDENTIFIER || named.next_if_eq(&node).is_some() {
                visit(analysis, &mut state, node)?;
            }
        }
        if state.role == "production" {
            note_element_reads(analysis, &path, &table, &nodes);
            note_typed_targets(analysis, &path, &table, |name| may_be_typed_target(&state, name))?;
        }
    }
    Ok(())
}
