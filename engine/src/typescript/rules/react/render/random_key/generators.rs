//! `render/key-generators.mts`: which calls generate a value that changes on every render, and which exports of an
//! imported file return one.
use crate::typescript::resolve::{note_unread, with_side_parsed};
use crate::typescript::rules::react::string_of;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::{Node, View};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

const GLOBAL_GENERATORS: [&str; 11] = [
    "Math.random",
    "Date.now",
    "performance.now",
    "crypto.randomUUID",
    "randomUUID",
    "uuid",
    "uuidv4",
    "v4",
    "nanoid",
    "cuid",
    "createId",
];
const GENERATOR_MODULES: [&str; 7] = [
    "uuid",
    "nanoid",
    "nanoid/non-secure",
    "cuid",
    "@paralleldrive/cuid2",
    "ulid",
    "short-uuid",
];
const CRYPTO_MODULES: [&str; 2] = ["crypto", "node:crypto"];
const GLOBAL_OBJECTS: [&str; 3] = ["window", "globalThis", "self"];
const FUNCTION_LIKE: [&str; 13] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
    "TSFunctionType",
    "TSConstructorType",
    "TSMethodSignature",
    "TSCallSignatureDeclaration",
    "TSConstructSignatureDeclaration",
    "TSIndexSignature",
    "MethodDefinition",
    "TSAbstractMethodDefinition",
];

/// What a name is bound to at the top of a file: `source` is the module an import comes from.
#[derive(Clone, Default)]
pub struct Binding {
    pub bound: bool,
    pub source: Option<String>,
}

type Stamped = (Option<SystemTime>, u64);
type Exports = Option<Arc<HashSet<String>>>;

static CACHE: LazyLock<Mutex<HashMap<PathBuf, (Stamped, Exports)>>> = LazyLock::new(Default::default);

pub fn is_generator_module(source: &str) -> bool {
    GENERATOR_MODULES.contains(&source)
}

/// `generatorCall`: the dotted name when the call generates a value.
pub fn generator_call(names: &[String], binding: &Binding) -> Option<String> {
    let generates = if binding.bound {
        binding.source.as_deref().is_some_and(|source| {
            GENERATOR_MODULES.contains(&source)
                || (CRYPTO_MODULES.contains(&source) && names.last().map(String::as_str) == Some("randomUUID"))
        })
    } else {
        let without_global = match names {
            [first, rest @ ..] if !rest.is_empty() && GLOBAL_OBJECTS.contains(&first.as_str()) => rest,
            all => all,
        };
        GLOBAL_GENERATORS.contains(&without_global.join(".").as_str())
    };
    generates.then(|| names.join("."))
}

fn is_function_like(node: Node) -> bool {
    FUNCTION_LIKE.contains(&node.kind())
        || (node.is("Property") && (node.flag("method") || matches!(node.text("kind").as_deref(), Some("get" | "set"))))
}

/// `chainNames`: the names of a plain `a.b.c` chain.
fn chain_names(expression: Node) -> Option<Vec<String>> {
    let mut members = Vec::new();
    let mut current = expression;
    while current.is("MemberExpression") && !current.flag("computed") {
        members.push(name_of(current.node("property")));
        let object = current.node("object")?;
        if object.start() != current.start() {
            return None;
        }
        current = object;
    }
    if !current.is("Identifier") {
        return None;
    }
    let mut names = vec![name_of(Some(current))?];
    names.extend(members.into_iter().rev().flatten());
    Some(names)
}

fn statement_bindings(statement: Node, bindings: &mut HashMap<String, Binding>) {
    match statement.kind() {
        "ImportDeclaration" => {
            let source = statement.node("source").and_then(string_of);
            for specifier in statement.nodes("specifiers") {
                if let Some(local) = name_of(specifier.node("local")) {
                    bindings.insert(
                        local,
                        Binding {
                            bound: true,
                            source: source.clone(),
                        },
                    );
                }
            }
        }
        "FunctionDeclaration" | "TSDeclareFunction" => {
            if let Some(name) = name_of(statement.node("id")) {
                bindings.insert(
                    name,
                    Binding {
                        bound: true,
                        source: None,
                    },
                );
            }
        }
        "VariableDeclaration" => {
            for declarator in statement.nodes("declarations") {
                let id = declarator.node("id").filter(|id| id.is("Identifier"));
                if let Some(name) = name_of(id) {
                    bindings.insert(
                        name,
                        Binding {
                            bound: true,
                            source: None,
                        },
                    );
                }
            }
        }
        _ => {}
    }
}

/// The statement an `export` modifier belongs to: `export function f`, `export const x`, `export default function f`.
fn exported_statement(statement: Node) -> Option<Node> {
    match statement.kind() {
        "ExportNamedDeclaration" => statement.node("declaration"),
        "ExportDefaultDeclaration" => statement
            .node("declaration")
            .filter(|declaration| declaration.node("id").is_some()),
        _ => None,
    }
}

/// Whether an opening parenthesis is written between the two offsets, outside comments.
fn opens_parenthesis(text: &str, from: usize, to: usize) -> bool {
    let bytes = &text.as_bytes()[from.min(to)..to];
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], bytes.get(at + 1)) {
            (b'/', Some(b'/')) => {
                at += bytes[at..]
                    .iter()
                    .position(|byte| matches!(byte, b'\n' | b'\r'))
                    .unwrap_or(bytes.len() - at);
            }
            (b'/', Some(b'*')) => {
                at += 2 + bytes[at + 2..]
                    .windows(2)
                    .position(|pair| pair == b"*/")
                    .map_or(bytes.len(), |end| end + 2);
            }
            (b'(', _) => return true,
            _ => at += 1,
        }
    }
    false
}

/// Whether the initializer is written in parentheses: the compiler keeps those as a node of their own.
fn is_parenthesized(text: &str, declarator: Node, init: Node) -> bool {
    let Some(id) = declarator.node("id") else { return false };
    let after_id = id
        .node("typeAnnotation")
        .map_or(id.end(), |annotation| annotation.end().max(id.end()));
    opens_parenthesis(text, after_id as usize, init.start() as usize)
}

/// `exportedFunctionsOf`: the functions a statement declares by name.
fn declared_functions<'v>(statement: Node<'v>, text: &str) -> Vec<(String, Node<'v>)> {
    if statement.is("FunctionDeclaration") || statement.is("TSDeclareFunction") {
        return name_of(statement.node("id"))
            .map(|name| (name, statement))
            .into_iter()
            .collect();
    }
    let declarations = if statement.is("VariableDeclaration") {
        statement.nodes("declarations")
    } else {
        Vec::new()
    };
    declarations
        .into_iter()
        .filter_map(|declarator| {
            let name = name_of(declarator.node("id").filter(|id| id.is("Identifier")))?;
            let init = declarator.node("init")?;
            let function = init.is("ArrowFunctionExpression") || init.is("FunctionExpression");
            (function && !is_parenthesized(text, declarator, init)).then_some((name, init))
        })
        .collect()
}

/// `returnedExpressions`: the values a function returns, not looking into the functions inside it.
fn returned_expressions(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    let mut pending = body.children();
    let mut returned = Vec::new();
    let mut at = 0;
    while let Some(node) = pending.get(at).copied() {
        at += 1;
        if node.is("ReturnStatement") {
            returned.extend(node.node("argument"));
        }
        if !is_function_like(node) {
            pending.extend(node.children());
        }
    }
    returned
}

/// `generatesIn`: whether a value read from the expression is generated, not looking into nested functions.
fn generates_in(expression: Node, bindings: &HashMap<String, Binding>, text: &str) -> bool {
    let unbound = Binding::default();
    let mut pending = vec![expression];
    while let Some(node) = pending.pop() {
        let plain_date = |callee: Node| {
            callee.is("Identifier")
                && callee.name().as_deref() == Some("Date")
                && !opens_parenthesis(text, node.start() as usize + "new".len(), callee.start() as usize)
        };
        let clock = node.is("NewExpression")
            && node.node("callee").is_some_and(plain_date)
            && node.list("arguments").is_empty()
            && !bindings.contains_key("Date");
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.start() == node.start());
        let names = callee.and_then(chain_names);
        let generated =
            names.is_some_and(|names| generator_call(&names, bindings.get(&names[0]).unwrap_or(&unbound)).is_some());
        if clock || generated {
            return true;
        }
        if !is_function_like(node) {
            pending.extend(node.children());
        }
    }
    false
}

/// The names, `Some(None)` when the file does not parse cleanly, `None` when it cannot be read.
fn generating_exports(file: &Path) -> Option<Option<HashSet<String>>> {
    let text = crate::engine::encoding::typescript_lossy(&std::fs::read(file).ok()?);
    let found = with_side_parsed(&file.to_string_lossy(), &text, |parsed| {
        let view = View::of(parsed.program, parsed.halves);
        let statements = view.program().nodes("body");
        let mut bindings = HashMap::new();
        for statement in &statements {
            statement_bindings(exported_statement(*statement).unwrap_or(*statement), &mut bindings);
        }
        statements
            .iter()
            .filter_map(|statement| exported_statement(*statement))
            .flat_map(|statement| declared_functions(statement, &text))
            .filter(|(_, function)| {
                returned_expressions(*function)
                    .into_iter()
                    .any(|expression| generates_in(expression, &bindings, &text))
            })
            .map(|(name, _)| name)
            .collect::<HashSet<String>>()
    });
    Some(found)
}

fn stamp_of(file: &Path) -> Option<Stamped> {
    let meta = std::fs::metadata(file).ok()?;
    Some((meta.modified().ok(), meta.len()))
}

/// `exportGenerates`: whether the file exports a function of that name whose returned value is generated.
pub fn export_generates(file: &Path, name: &str) -> bool {
    let Some(stamp) = stamp_of(file) else { return false };
    let cached = CACHE
        .lock()
        .expect("lock")
        .get(file)
        .filter(|(known, _)| *known == stamp)
        .map(|(_, found)| found.clone());
    let exports = cached.unwrap_or_else(|| {
        let found = generating_exports(file)
            .unwrap_or_else(|| Some(HashSet::new()))
            .map(Arc::new);
        CACHE
            .lock()
            .expect("lock")
            .insert(file.to_path_buf(), (stamp, found.clone()));
        found
    });
    if exports.is_none() {
        note_unread(file);
    }
    exports.is_some_and(|exports| exports.contains(name))
}
