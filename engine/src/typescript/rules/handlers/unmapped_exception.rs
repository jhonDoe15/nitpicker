//! `no-unmapped-exception`: a method of a Nest controller or resolver that carries a route decorator can throw
//! (itself, or through project functions up to four calls away) a class that no exception filter in scope maps
//! to a client status. Written against the compiler's trees, like the plugin rule: the handler's body, the
//! callees' bodies and the filters' classes are walked in whichever file they are.
use crate::typescript::rules::Context;
use crate::typescript::rules::contracts::infrastructure::interpolate;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::breadth_first;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as k;
use std::collections::HashSet;
use std::rc::Rc;

const RULE: &str = "no-unmapped-exception";
const MESSAGE: &str = "`{{handler}}` can throw `{{error}}`{{path}}, which no exception filter in scope maps, so the client gets a 500 and the error tracker is paged. Give the class a status once: extend `HttpException` or one of its subclasses (`NotFoundException`, `ForbiddenException`, `BadRequestException`), or catch it in the shared filter with `@Catch({{error}})` registered through `APP_FILTER`. An exception fits only when this class is a server error.";
const CONTROLLERS: [&str; 2] = ["Controller", "Resolver"];
const HANDLERS: [&str; 14] = [
    "Get",
    "Post",
    "Put",
    "Patch",
    "Delete",
    "All",
    "Head",
    "Options",
    "Search",
    "Sse",
    "Query",
    "Mutation",
    "Subscription",
    "ResolveField",
];
const FRAMEWORK_STATUS_CLASSES: [&str; 5] = [
    "HttpException",
    "GraphQLError",
    "ApolloError",
    "RpcException",
    "WsException",
];
const REGISTRATIONS: [&str; 2] = ["APP_FILTER", "useGlobalFilters"];
const BODIED: [u32; 7] = [
    k::FUNCTION_DECLARATION,
    k::METHOD_DECLARATION,
    k::FUNCTION_EXPRESSION,
    k::ARROW_FUNCTION,
    k::GET_ACCESSOR,
    k::SET_ACCESSOR,
    k::CONSTRUCTOR,
];
const MAX_DEPTH: usize = 4;
const MAX_FUNCTIONS: usize = 200;
const MAX_ANCESTORS: usize = 12;
const ALIAS_ROUNDS: usize = 3;

/// The filters registered for the whole program, found once per run: they do not depend on the handler.
#[derive(Default)]
struct Registered(Option<Vec<At>>);

fn text_of(node: &At) -> String {
    node.table.node_text(node.index).to_string()
}

fn is_class_like(node: &At) -> bool {
    node.is(k::CLASS_DECLARATION) || node.is(k::CLASS_EXPRESSION)
}

/// `isProjectDeclaration`: not a declaration file, not under `node_modules`.
fn is_project(node: &At) -> bool {
    !is_declaration_file(&node.path) && !node.path.contains("/node_modules/")
}

fn class_label(class: &At) -> String {
    class
        .child("name")
        .and_then(|name| name.text())
        .unwrap_or_else(|| "anonymous class".to_string())
}

fn decorators(node: &At) -> Vec<At> {
    node.listed("modifiers")
        .into_iter()
        .filter(|modifier| modifier.is(k::DECORATOR))
        .collect()
}

fn decorator_name(decorator: &At) -> Option<String> {
    let expression = decorator.child("expression")?;
    let callee = if expression.is(k::CALL_EXPRESSION) {
        expression.child("expression")?
    } else {
        expression
    };
    if callee.is(k::IDENTIFIER) {
        callee.text()
    } else if callee.is(k::PROPERTY_ACCESS_EXPRESSION) {
        callee.child("name")?.text()
    } else {
        None
    }
}

fn decorator_arguments(decorator: &At) -> Vec<At> {
    match decorator.child("expression") {
        Some(expression) if expression.is(k::CALL_EXPRESSION) => expression.listed("arguments"),
        _ => Vec::new(),
    }
}

fn decorated_with(node: &At, names: &[&str]) -> Vec<At> {
    decorators(node)
        .into_iter()
        .filter(|decorator| decorator_name(decorator).is_some_and(|name| names.contains(&name.as_str())))
        .collect()
}

/// `valueSymbol`: a shorthand property names the value it stands for, any other node its symbol through an alias.
fn value_symbol(types: &mut Types, node: &At) -> Option<Rc<Symbol>> {
    let shorthand = node.parent().filter(|parent| {
        parent.is(k::SHORTHAND_PROPERTY_ASSIGNMENT) && parent.child("name").is_some_and(|name| name.same(node))
    });
    if let Some(parent) = shorthand {
        return types.shorthand_value_symbol(&parent.handle());
    }
    let symbol = types.symbol_at_handle(&node.handle());
    types.unaliased(symbol)
}

/// One round of `classDeclarationOf`: the class the expression names, or the initializer to follow next.
fn declared_class(types: &mut Types, expression: &At) -> (Option<At>, Option<At>) {
    let target = if expression.is(k::NEW_EXPRESSION) {
        expression.child("expression").unwrap_or_else(|| expression.clone())
    } else {
        expression.clone()
    };
    let handles = value_symbol(types, &target)
        .map(|symbol| symbol.declarations.clone())
        .unwrap_or_default();
    let declarations: Vec<At> = handles.iter().filter_map(|handle| At::of(types, handle)).collect();
    if let Some(class) = declarations.iter().find(|declaration| is_class_like(declaration)) {
        return (Some(class.clone()), None);
    }
    let initializer = declarations
        .iter()
        .find(|declaration| declaration.is(k::VARIABLE_DECLARATION) && declaration.child("initializer").is_some())
        .and_then(|variable| variable.child("initializer"));
    (None, initializer)
}

/// `classDeclarationOf`: the class an expression names, through up to three variable initializers.
fn class_declaration_of(types: &mut Types, expression: Option<&At>) -> Option<At> {
    let mut next = expression.cloned();
    for _ in 0..ALIAS_ROUNDS {
        let current = next.take()?;
        let (found, following) = declared_class(types, &current);
        if found.is_some() {
            return found;
        }
        next = following;
    }
    None
}

fn extends_base(class: &At) -> Option<At> {
    let clause = class
        .listed("heritageClauses")
        .into_iter()
        .find(|clause| text_of(clause).starts_with("extends"))?;
    clause.listed("types").into_iter().next()?.child("expression")
}

/// `ancestorsOf`: the class and the classes it extends, at most twelve ancestors up.
fn ancestors_of(types: &mut Types, class: &At) -> Vec<At> {
    let mut chain = vec![class.clone()];
    let mut next = 0;
    while next < chain.len() {
        let parent = if chain.len() > MAX_ANCESTORS {
            None
        } else {
            extends_base(&chain[next]).and_then(|base| class_declaration_of(types, Some(&base)))
        };
        if let Some(parent) = parent.filter(|parent| !chain.iter().any(|member| member.same(parent))) {
            chain.push(parent);
        }
        next += 1;
    }
    chain
}

fn has_framework_status(chain: &[At]) -> bool {
    chain
        .iter()
        .any(|class| !is_project(class) && FRAMEWORK_STATUS_CLASSES.contains(&class_label(class).as_str()))
}

/// The last class of the chain extends something that is not a name (a mixin call): nothing is known about it.
fn has_opaque_base(chain: &[At]) -> bool {
    chain
        .last()
        .and_then(extends_base)
        .is_some_and(|base| !base.is(k::IDENTIFIER) && !base.is(k::PROPERTY_ACCESS_EXPRESSION))
}

fn instance_checks(types: &mut Types, filter: &At) -> Vec<At> {
    let mut classes = Vec::new();
    for node in breadth_first(filter) {
        let checks = node.is(k::BINARY_EXPRESSION)
            && node
                .child("operatorToken")
                .is_some_and(|operator| operator.is(k::INSTANCE_OF_KEYWORD));
        if checks {
            classes.extend(class_declaration_of(types, node.child("right").as_ref()));
        }
    }
    classes
}

/// `filterCoverage`: the classes a `@Catch` filter takes: its arguments, or the `instanceof` checks of its body
/// when it catches everything.
fn filter_coverage(types: &mut Types, filter: &At) -> Vec<At> {
    let Some(decorator) = decorated_with(filter, &["Catch"]).into_iter().next() else {
        return Vec::new();
    };
    let caught = decorator_arguments(&decorator);
    if caught.is_empty() {
        return instance_checks(types, filter);
    }
    let mut classes: Vec<At> = caught
        .iter()
        .filter_map(|argument| class_declaration_of(types, Some(argument)))
        .collect();
    if caught
        .iter()
        .any(|argument| argument.is(k::IDENTIFIER) && argument.text().as_deref() == Some("Error"))
    {
        classes.extend(instance_checks(types, filter));
    }
    classes
}

fn local_filters(types: &mut Types, declarations: &[&At]) -> Vec<At> {
    let arguments: Vec<At> = declarations
        .iter()
        .flat_map(|declaration| decorated_with(declaration, &["UseFilters"]))
        .flat_map(|decorator| decorator_arguments(&decorator))
        .collect();
    arguments
        .iter()
        .filter_map(|argument| class_declaration_of(types, Some(argument)))
        .collect()
}

fn property_name(property: &At) -> Option<String> {
    let name = property.child("name")?;
    if name.is(k::IDENTIFIER) || name.is(k::STRING_LITERAL) {
        name.text()
    } else {
        None
    }
}

fn property_named(object: &At, name: &str) -> Option<At> {
    let property = object
        .listed("properties")
        .into_iter()
        .find(|candidate| property_name(candidate).as_deref() == Some(name))?;
    if property.is(k::SHORTHAND_PROPERTY_ASSIGNMENT) {
        property.child("name")
    } else if property.is(k::PROPERTY_ASSIGNMENT) {
        property.child("initializer")
    } else {
        None
    }
}

/// `{ provide: APP_FILTER, useClass: Filter }` (or `useValue`).
fn provided_filter(types: &mut Types, node: &At) -> Option<At> {
    if !node.is(k::OBJECT_LITERAL_EXPRESSION) {
        return None;
    }
    let provide = property_named(node, "provide")?;
    if text_of(&provide) != "APP_FILTER" {
        return None;
    }
    let used = property_named(node, "useClass").or_else(|| property_named(node, "useValue"));
    class_declaration_of(types, used.as_ref())
}

fn registered_filters(types: &mut Types, node: &At) -> Vec<At> {
    let registration = node.is(k::CALL_EXPRESSION)
        && node.child("expression").is_some_and(|callee| {
            callee.is(k::PROPERTY_ACCESS_EXPRESSION)
                && callee.child("name").and_then(|name| name.text()).as_deref() == Some("useGlobalFilters")
        });
    if !registration {
        return provided_filter(types, node).into_iter().collect();
    }
    node.listed("arguments")
        .iter()
        .filter_map(|argument| class_declaration_of(types, Some(argument)))
        .collect()
}

/// `globalFilters`: the filters registered through `APP_FILTER` or `useGlobalFilters` in the project's files.
/// The files are read from disk to find the registering ones, so only those are walked on the compiler's trees.
fn global_filters(types: &mut Types) -> Vec<At> {
    let mut found = Vec::new();
    for file in types.program_files() {
        if is_declaration_file(&file) || file.contains("/node_modules/") {
            continue;
        }
        let registers = crate::engine::encoding::read_typescript(&file)
            .is_ok_and(|text| REGISTRATIONS.iter().any(|name| text.contains(name)));
        let Some(table) = types.table_of(&file).filter(|_| registers) else {
            continue;
        };
        let root = At {
            table,
            path: Rc::from(file.as_str()),
            index: ROOT,
        };
        for node in breadth_first(&root) {
            found.extend(registered_filters(types, &node));
        }
    }
    found
}

fn cached_global_filters(types: &mut Types) -> Vec<At> {
    let mut stored: Registered = types.take_store();
    let filters = match stored.0.clone() {
        Some(known) => known,
        None => {
            let computed = global_filters(types);
            if types.refused.is_none() {
                stored.0 = Some(computed.clone());
            }
            computed
        }
    };
    types.put_store(stored);
    filters
}

fn is_bodied(node: &At) -> bool {
    BODIED.contains(&node.kind()) && node.child("body").is_some()
}

fn function_label(declaration: &At) -> String {
    let name = declaration
        .child("name")
        .map(|name| text_of(&name))
        .unwrap_or_else(|| "anonymous function".to_string());
    let owner = declaration
        .parent()
        .filter(is_class_like)
        .and_then(|class| class.child("name"))
        .and_then(|name| name.text());
    match owner {
        Some(owner) => format!("{owner}.{name}"),
        None => name,
    }
}

/// A function or class declaration, or a function stored in a variable or property: code that runs only when
/// something else calls it, so what it throws is not the walked function's.
fn is_stored_function(node: &At) -> bool {
    if node.is(k::FUNCTION_DECLARATION) || is_class_like(node) {
        return true;
    }
    let function = node.is(k::ARROW_FUNCTION) || node.is(k::FUNCTION_EXPRESSION);
    function
        && node
            .parent()
            .is_some_and(|parent| parent.is(k::VARIABLE_DECLARATION) || parent.is(k::PROPERTY_ASSIGNMENT))
}

/// The receiver of `.catch(...)`: its throws are caught by the handler.
fn is_caught_receiver(node: &At) -> bool {
    let Some(access) = node.parent().filter(|parent| {
        parent.is(k::PROPERTY_ACCESS_EXPRESSION) && parent.child("expression").is_some_and(|inner| inner.same(node))
    }) else {
        return false;
    };
    access.child("name").and_then(|name| name.text()).as_deref() == Some("catch")
        && access.parent().is_some_and(|call| {
            call.is(k::CALL_EXPRESSION) && call.child("expression").is_some_and(|callee| callee.same(&access))
        })
}

/// In a `try` with a `catch`, only what the catch clause and the `finally` block do can leave the function.
fn children_of(node: &At) -> Vec<At> {
    if let Some(clause) = node.child("catchClause").filter(|_| node.is(k::TRY_STATEMENT)) {
        return std::iter::once(clause).chain(node.child("finallyBlock")).collect();
    }
    node.children()
        .into_iter()
        .filter(|child| !(is_stored_function(child) || is_caught_receiver(child)))
        .collect()
}

fn without_parentheses(node: At) -> At {
    let mut current = node;
    while current.is(k::PARENTHESIZED_EXPRESSION) {
        let Some(inner) = current.child("expression") else {
            break;
        };
        current = inner;
    }
    current
}

fn thrown_class(types: &mut Types, node: &At) -> Option<At> {
    if !node.is(k::THROW_STATEMENT) {
        return None;
    }
    let expression = without_parentheses(node.child("expression")?);
    let class = if expression.is(k::NEW_EXPRESSION) {
        class_declaration_of(types, Some(&expression))
    } else {
        None
    };
    class.filter(is_project)
}

fn called_function(types: &mut Types, call: &At) -> Option<At> {
    let declaration = types.resolved_declaration_of(&call.handle())?;
    let declaration = At::of(types, &declaration)?;
    (is_bodied(&declaration) && is_project(&declaration)).then_some(declaration)
}

struct Item {
    declaration: At,
    path: Vec<String>,
    depth: usize,
}

type Thrown = Vec<(At, Vec<String>)>;

/// `thrownClasses`: breadth first over the functions the handler calls, each with the first path that reaches
/// a throw of a project class.
fn thrown_classes(types: &mut Types, handler: &At) -> Thrown {
    let mut thrown: Thrown = Vec::new();
    let key = |node: &At| (node.path.to_string(), node.index);
    let mut seen: HashSet<(String, u32)> = HashSet::from([key(handler)]);
    let mut pending = vec![Item {
        declaration: handler.clone(),
        path: Vec::new(),
        depth: 0,
    }];
    let mut next = 0;
    while next < pending.len() {
        if seen.len() > MAX_FUNCTIONS {
            break;
        }
        let (declaration, path, depth) = (
            pending[next].declaration.clone(),
            pending[next].path.clone(),
            pending[next].depth,
        );
        next += 1;
        let mut nodes: Vec<At> = declaration.child("body").into_iter().collect();
        let mut at = 0;
        while at < nodes.len() {
            let node = nodes[at].clone();
            at += 1;
            if let Some(class) =
                thrown_class(types, &node).filter(|class| !thrown.iter().any(|(known, _)| known.same(class)))
            {
                thrown.push((class, path.clone()));
            }
            if (node.is(k::CALL_EXPRESSION) || node.is(k::NEW_EXPRESSION)) && depth < MAX_DEPTH {
                if let Some(callee) = called_function(types, &node).filter(|callee| !seen.contains(&key(callee))) {
                    seen.insert(key(&callee));
                    let mut through = path.clone();
                    through.push(function_label(&callee));
                    pending.push(Item {
                        declaration: callee,
                        path: through,
                        depth: depth + 1,
                    });
                }
            }
            nodes.extend(children_of(&node));
        }
    }
    thrown
}

fn path_text(path: &[String]) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!(
            " (through {})",
            path.iter()
                .map(|step| format!("`{step}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// What the plugin's `handlerOf` finds: a bodied method of a controller or resolver class that carries a route
/// decorator. The method and its class.
fn handler_of(types: &mut Types, start: u32, end: u32) -> Option<(At, At)> {
    let Some(handle) = types.handle_at(Some(k::METHOD_DECLARATION), start, end) else {
        types.refuse("no compiler node for a method");
        return None;
    };
    let method = At::of(types, &handle)?;
    let owner = method.parent().filter(is_class_like)?;
    let routed = is_bodied(&method)
        && !decorated_with(&owner, &CONTROLLERS).is_empty()
        && !decorated_with(&method, &HANDLERS).is_empty();
    routed.then_some((method, owner))
}

fn is_mapped(types: &mut Types, thrown: &At, filters: &[At], coverage: &mut Vec<Option<Vec<At>>>) -> bool {
    let chain = ancestors_of(types, thrown);
    if has_framework_status(&chain) || has_opaque_base(&chain) {
        return true;
    }
    for (index, filter) in filters.iter().enumerate() {
        if coverage[index].is_none() {
            coverage[index] = Some(filter_coverage(types, filter));
        }
        if coverage[index]
            .iter()
            .flatten()
            .any(|caught| chain.iter().any(|member| member.same(caught)))
        {
            return true;
        }
    }
    false
}

fn unmapped_in(types: &mut Types, method: &At, owner: &At) -> Vec<String> {
    let thrown = thrown_classes(types, method);
    if thrown.is_empty() {
        return Vec::new();
    }
    let mut filters = local_filters(types, &[method, owner]);
    filters.extend(cached_global_filters(types));
    let mut coverage: Vec<Option<Vec<At>>> = vec![None; filters.len()];
    let name = format!(
        "{}.{}",
        class_label(owner),
        method.child("name").map(|name| text_of(&name)).unwrap_or_default()
    );
    let mut messages = Vec::new();
    for (class, path) in thrown {
        if !is_mapped(types, &class, &filters, &mut coverage) {
            messages.push(interpolate(
                MESSAGE,
                &[
                    ("handler", &name),
                    ("error", &class_label(&class)),
                    ("path", &path_text(&path)),
                ],
            ));
        }
    }
    messages
}

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for node in view.nodes() {
        if !node.is("MethodDefinition") || node.text("kind").as_deref() != Some("method") {
            continue;
        }
        let Some(key) = node.node("key") else { continue };
        let mut types = types.borrow_mut();
        if let Some((method, owner)) = handler_of(&mut types, node.start(), node.end()) {
            found.extend(
                unmapped_in(&mut types, &method, &owner)
                    .into_iter()
                    .map(|message| (key.start(), key.end(), message)),
            );
        }
        if types.refused.is_some() {
            return;
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
