//! `no-unsafe-path-join`: an `fs` call or `res.sendFile` on a path built from a parameter with no containment
//! check on the variable that holds it.
mod containment;
mod guard_calls;
mod listed;
mod references;
mod sources;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::leaves::write_exprs;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::{ModuleBindings, imported_callee_name, module_bindings};
use containment::{CONTAINMENT_WRAPPERS, Check, EXITS, dots_surround, is_contained, removes_every_dot};
use guard_calls::calls_throwing_guard;
use listed::{is_entry_of_listed_base, is_listed_constant, unwrap_of};
use sources::{FS_MODULES, PATH_MODULES, is_module_call};

const RULE: &str = "no-unsafe-path-join";
const MESSAGE: &str = "A path built from a parameter can leave the base directory with `../`. Resolve it into a variable and check containment on that variable in an `if` that returns or throws: `const full = path.resolve(base, name); if (!full.startsWith(base + path.sep)) { return { kind: 'outside-base' }; }`. An exception fits only when the parameter is a fixed file name.";
const TWO_PATH_FUNCTIONS: [&str; 5] = ["rename", "copyFile", "cp", "symlink", "link"];
const FS_FUNCTIONS: [&str; 21] = [
    "readFile", "writeFile", "appendFile", "readdir", "unlink", "rm", "rmdir", "stat", "lstat", "access", "exists", "mkdir", "open", "opendir",
    "readlink", "realpath", "truncate", "chmod", "chown", "utimes", "createReadStream",
];
const PATH_BUILDERS: [&str; 3] = ["join", "resolve", "normalize"];
const MAX_TAINT_STEPS: usize = 50;
const JOINED_TEMPLATE_PARTS: usize = 3;

pub struct Scope<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub fs: ModuleBindings,
    pub path_module: ModuleBindings,
}

fn is_named(name: &str, list: &[&str]) -> bool {
    list.contains(&name) || name.strip_suffix("Sync").is_some_and(|base| list.contains(&base))
}

fn sink_paths<'s>(call: Node<'s>, fs: &ModuleBindings) -> Vec<Node<'s>> {
    let arguments: Vec<Node> = call.list("arguments").into_iter().flatten().collect();
    let name = call.node("callee").and_then(|callee| imported_callee_name(callee, fs));
    if let Some(name) = name {
        let two = is_named(&name, &TWO_PATH_FUNCTIONS);
        if is_named(&name, &FS_FUNCTIONS) || two || matches!(name.as_str(), "createWriteStream" | "watch") {
            return arguments.into_iter().take(if two { 2 } else { 1 }).collect();
        }
    }
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"));
    let sends = callee.and_then(|callee| callee.node("property")).and_then(|property| property.name()).as_deref() == Some("sendFile");
    if sends { arguments.into_iter().take(1).collect() } else { Vec::new() }
}

fn fs_bindings(program: Node) -> ModuleBindings {
    let mut bindings = module_bindings(program, FS_MODULES);
    let promises: Vec<String> = bindings.named.iter().filter(|(_, imported)| *imported == "promises").map(|(local, _)| local.clone()).collect();
    bindings.namespaces.extend(promises);
    bindings
}

fn text_of(node: Node, key: &str) -> Option<String> {
    node.text(key).map(|text| text.into_owned())
}

fn quasi_cooked(template: Node, index: usize) -> Option<String> {
    let quasi = template.nodes("quasis").into_iter().nth(index)?;
    match quasi.get("value") {
        Value::Node(value) => template.view.at(value).text("cooked").map(|text| text.into_owned()),
        _ => None,
    }
}

fn is_concatenation(node: Node) -> bool {
    node.is("BinaryExpression") && text_of(node, "operator").as_deref() == Some("+")
}

impl<'s> Scope<'_, '_, 's> {
    fn path_callee(&self, call: Node) -> Option<String> {
        call.node("callee").and_then(|callee| imported_callee_name(callee, &self.path_module))
    }

    /// `boundValues`: a single `var/let/const` definition's initializer, the collection a `for...of` takes it from,
    /// and every value written to it.
    fn bound_values(&self, identifier: Node<'s>) -> Vec<Node<'s>> {
        let Some(variable) = variable_of(self.scopes, identifier) else { return Vec::new() };
        let definitions = self.scopes.defs(variable);
        let [definition] = definitions.as_slice() else { return Vec::new() };
        if definition.kind != DefKind::Variable {
            return Vec::new();
        }
        let declaration = definition.node.parent();
        let iteration = declaration.and_then(|declaration| declaration.parent().filter(|lp| lp.is("ForOfStatement") && lp.node("left") == Some(declaration))).and_then(|lp| lp.node("right"));
        let mut values: Vec<Node> = Vec::new();
        for value in definition.node.node("init").into_iter().chain(iteration).chain(write_exprs(self.scopes, identifier)) {
            if !values.contains(&value) {
                values.push(value);
            }
        }
        values
    }

    fn is_parameter(&self, identifier: Node) -> bool {
        defs(self.scopes, identifier).iter().any(|definition| definition.kind == DefKind::Parameter)
    }

    fn taint_sources(&self, expression: Node<'s>) -> Vec<Node<'s>> {
        let inner = unwrap_of(expression, &CONTAINMENT_WRAPPERS);
        if inner != expression {
            return vec![inner];
        }
        match expression.kind() {
            "Identifier" => self.bound_values(expression),
            "CallExpression" => {
                if self.path_callee(expression).as_deref() == Some("basename") {
                    Vec::new()
                } else {
                    expression.node("callee").into_iter().chain(expression.list("arguments").into_iter().flatten()).collect()
                }
            }
            "MemberExpression" => expression.node("object").into_iter().collect(),
            "TemplateLiteral" => expression.nodes("expressions"),
            "BinaryExpression" | "LogicalExpression" => expression.node("left").into_iter().chain(expression.node("right")).collect(),
            "ConditionalExpression" => expression.node("consequent").into_iter().chain(expression.node("alternate")).collect(),
            "SpreadElement" | "AwaitExpression" => expression.node("argument").into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// With `dot_free_is_safe`, a value with every dot replaced is clean unless a call or member read transforms it.
    fn is_tainted(&self, expression: Node<'s>, dot_free_is_safe: bool) -> bool {
        let mut pending = vec![(expression, dot_free_is_safe)];
        let mut index = 0;
        while index < pending.len() {
            let (current, safe) = pending[index];
            index += 1;
            if current.is("Identifier") && self.is_parameter(current) {
                return true;
            }
            if pending.len() < MAX_TAINT_STEPS && !(safe && removes_every_dot(current)) {
                let next_safe = safe && !matches!(current.kind(), "CallExpression" | "MemberExpression") && !dots_surround(current);
                pending.extend(self.taint_sources(current).into_iter().map(|source| (source, next_safe)));
            }
        }
        false
    }

    /// `pathParts`: a path builder's arguments, a template's placeholders (with a leading text as no node), or the
    /// operands of a `+` chain.
    fn path_parts(&self, node: Node<'s>) -> Option<Vec<Option<Node<'s>>>> {
        if node.is("CallExpression") {
            let builds = self.path_callee(node).is_some_and(|callee| PATH_BUILDERS.contains(&callee.as_str()));
            return builds.then(|| node.list("arguments"));
        }
        if node.is("TemplateLiteral") {
            let starts_with_text = quasi_cooked(node, 0).as_deref() != Some("");
            let expressions = node.nodes("expressions").into_iter().map(Some);
            return Some(if starts_with_text { std::iter::once(None).chain(expressions).collect() } else { expressions.collect() });
        }
        if !is_concatenation(node) {
            return None;
        }
        let mut leaves = Vec::new();
        let mut pending = vec![node];
        while let Some(current) = pending.pop() {
            if is_concatenation(current) {
                pending.extend(current.node("right"));
                pending.extend(current.node("left"));
            } else {
                leaves.push(Some(current));
            }
        }
        Some(leaves)
    }

    fn listed_entry_base(&self, node: Node<'s>, parts: &[Option<Node<'s>>]) -> Option<Node<'s>> {
        if node.is("CallExpression") && parts.len() == 2 && is_module_call(self.scopes, node, PATH_MODULES) && matches!(self.path_callee(node).as_deref(), Some("join" | "resolve")) {
            return parts[0];
        }
        let quasis = node.nodes("quasis").len();
        let simple = node.is("TemplateLiteral")
            && quasis == JOINED_TEMPLATE_PARTS
            && quasi_cooked(node, 0).as_deref() == Some("")
            && quasi_cooked(node, 1).as_deref() == Some("/")
            && quasi_cooked(node, 2).as_deref() == Some("");
        if simple { parts.first().copied().flatten() } else { None }
    }

    fn is_tainted_segment(&self, base: Option<Node<'s>>, segment: Option<Node<'s>>, dot_free_is_safe: bool) -> bool {
        segment.is_some_and(|segment| {
            !is_listed_constant(self, segment) && !is_entry_of_listed_base(self, base, segment) && self.is_tainted(segment, dot_free_is_safe)
        })
    }

    fn is_unsafe_build(&self, expression: Node<'s>) -> bool {
        let mut pending = vec![expression];
        let mut index = 0;
        while index < pending.len() {
            let node = unwrap_of(pending[index], &CONTAINMENT_WRAPPERS);
            index += 1;
            let parts = if node.is("Identifier") { None } else { self.path_parts(node) };
            let resolves = node.is("CallExpression") && self.path_callee(node).as_deref() == Some("resolve");
            let dot_free_is_safe = !resolves && !dots_surround(node);
            if let Some(parts) = &parts
                && parts.iter().skip(1).any(|segment| self.is_tainted_segment(self.listed_entry_base(node, parts), *segment, dot_free_is_safe))
            {
                return true;
            }
            if pending.len() < MAX_TAINT_STEPS {
                let next: Vec<Node> = if node.is("Identifier") { self.bound_values(node) } else { parts.unwrap_or_default().into_iter().flatten().collect() };
                pending.extend(next);
            }
        }
        false
    }
}

impl<'s> Scope<'_, '_, 's> {
    fn is_realpath(&self, call: Node) -> bool {
        let name = call.node("callee").and_then(|callee| imported_callee_name(callee, &self.fs));
        matches!(name.as_deref(), Some("realpath" | "realpathSync"))
    }

    fn is_pure_value(&self, node: Option<Node<'s>>) -> bool {
        let value = node.and_then(|node| if node.is("AwaitExpression") { node.node("argument") } else { Some(node) });
        let Some(value) = value else { return false };
        if !value.is("CallExpression") {
            return value.is("Identifier") || value.is("Literal");
        }
        let derives = self.is_realpath(value) || self.path_callee(value).is_some();
        derives && value.list("arguments").into_iter().all(|argument| self.is_pure_value(argument))
    }

    fn only_derives_paths(&self, statement: Node<'s>) -> bool {
        statement.is("VariableDeclaration") && statement.nodes("declarations").into_iter().all(|declarator| self.is_pure_value(declarator.node("init")))
    }

    /// `isCheckedOnceResolved`: `const real = realpathSync(joined)` followed, after nothing but path values,
    /// by a check that leaves when `real` is outside.
    fn is_checked_once_resolved(&self, sink: Node<'s>, argument: Node<'s>) -> bool {
        if !self.is_realpath(sink) || sink.list("arguments").first().copied().flatten() != Some(argument) {
            return false;
        }
        let value = sink.parent().filter(|parent| parent.is("AwaitExpression")).unwrap_or(sink);
        let Some(declarator) = value.parent().filter(|parent| parent.is("VariableDeclarator")) else { return false };
        let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else { return false };
        let constant = |declaration: &Node| text_of(*declaration, "kind").as_deref() == Some("const") && declaration.nodes("declarations").len() == 1;
        let Some(declaration) = declarator.parent().filter(constant) else { return false };
        let (Some(variable), Some(block)) = (variable_of(self.scopes, id), declaration.parent()) else { return false };
        let statements = block.nodes(if block.is("SwitchCase") { "consequent" } else { "body" });
        let Some(at) = statements.iter().position(|statement| *statement == declaration) else { return false };
        let check = Check { scope: self, variable };
        let guard = statements[at + 1..].iter().find(|statement| !self.only_derives_paths(**statement));
        guard.is_some_and(|guard| check.leaves_when_outside(*guard, &EXITS) || calls_throwing_guard(&check, *guard))
    }

    fn is_unsafe_argument(&self, sink: Node<'s>, argument: Node<'s>) -> bool {
        self.is_unsafe_build(argument) && !is_contained(self, sink, argument) && !self.is_checked_once_resolved(sink, argument)
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let program = view.program();
    let scope = Scope { scopes, fs: fs_bindings(program), path_module: module_bindings(program, PATH_MODULES) };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        if sink_paths(call, &scope.fs).into_iter().any(|argument| scope.is_unsafe_argument(call, argument)) {
            found.push((call.start(), call.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
