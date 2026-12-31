//! One finding per decoding call, known by the method, function or route around it.
use super::COMMAND;
use super::judge::{Candidate, Kind, Trust};
use crate::engine::report;
use crate::typescript::lines::LineTable;
use crate::typescript::value_flow::{Module, Project, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Span};
use oxc_semantic::{AstNode, NodeId};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

/// The trust to name: the gravest, and of those the first that names a claim.
fn gravest(trusts: &[Trust]) -> Option<&Trust> {
    let top = trusts.iter().map(|trust| trust.kind).max()?;
    let mut found = trusts.iter().filter(|trust| trust.kind == top);
    let first = found.clone().next();
    found.find(|trust| trust.claim.is_some()).or(first)
}

fn message(candidate: &Candidate, trust: &Trust) -> String {
    let reads = match &candidate.call {
        Some(call) => format!("`{call}` reads the token"),
        None => "The token is parsed by hand".to_string(),
    };
    let claim = trust.claim.as_deref();
    let its = claim.map_or_else(|| "what it says".to_string(), |claim| format!("its `{claim}`"));
    let trusts = match trust.kind {
        Kind::LetsIn => format!("{its} decides who is let in"),
        Kind::Token => format!("{its} goes into a new token or session"),
        Kind::Records => format!("{its} picks the records"),
        Kind::User => "it becomes the signed-in user".to_string(),
        Kind::Readable => "every token that can be read is let in".to_string(),
    };
    let named = claim.filter(|_| !matches!(trust.kind, Kind::User | Kind::Readable));
    let forged = named.map_or_else(
        || "such a token by hand".to_string(),
        |claim| format!("a token with any `{claim}`"),
    );
    format!(
        "{reads} without checking its signature, and {trusts}. Anyone can write {forged}. Check it with {} and the \
         key of whoever signed it, and trust only what that accepts.",
        candidate.check
    )
}

fn route(kind: AstKind) -> Option<String> {
    let AstKind::CallExpression(call) = kind else {
        return None;
    };
    let member = call.callee.as_member_expression()?;
    let method = member.static_property_name().and_then(oxc_str::JSStr::as_str)?;
    let Some(Expression::StringLiteral(path)) = call.arguments.first()?.as_expression() else {
        return None;
    };
    let path = path.value.as_str().filter(|path| path.starts_with('/'))?;
    ["get", "post", "put", "patch", "delete", "all"]
        .contains(&method)
        .then(|| format!("{} {path}", method.to_uppercase()))
}

/// The node to name a place from: the call that decodes, or what stands around the place.
fn anchor(module: &Module, place: Span) -> Option<NodeId> {
    let nodes = module.semantic.nodes();
    let call = nodes
        .iter()
        .find(|node| matches!(node.kind(), AstKind::CallExpression(call) if call.span == place));
    let around = || {
        nodes.iter().find(|node| {
            let span = node.kind().span_of();
            span.start <= place.start && place.end <= span.end
        })
    };
    call.or_else(around).map(AstNode::id)
}

/// The name of a function, or of the constant that holds it.
fn function_name(kind: AstKind) -> Option<String> {
    match kind {
        AstKind::Function(function) => function.id.as_ref().map(|id| id.name.to_string()),
        AstKind::VariableDeclarator(declarator) => {
            let holds = matches!(
                declarator.init.as_ref()?,
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
            );
            let id = declarator.id.get_binding_identifier().filter(|_| holds);
            id.map(|id| id.name.to_string())
        }
        _ => None,
    }
}

fn subject(module: &Module, place: Span) -> String {
    let nodes = module.semantic.nodes();
    let Some(at) = anchor(module, place) else {
        return String::new();
    };
    let mut method = None;
    for above in nodes.ancestor_ids(at) {
        let kind = nodes.kind(above);
        let found = route(kind)
            .or_else(|| member_name(kind, method.as_deref()))
            .or_else(|| function_name(kind));
        if found.is_some() {
            return found.unwrap_or_default();
        }
        if let AstKind::MethodDefinition(found) = kind {
            method = key_name(&found.key);
        }
    }
    method.unwrap_or_default()
}

/// The class and the method, once both are known.
fn member_name(kind: AstKind, method: Option<&str>) -> Option<String> {
    let AstKind::Class(class) = kind else {
        return None;
    };
    let class = class.id.as_ref().map_or_else(String::new, |id| id.name.to_string());
    method.map(|method| format!("{class}.{method}"))
}

trait SpanOf {
    fn span_of(&self) -> Span;
}

impl SpanOf for AstKind<'_> {
    fn span_of(&self) -> Span {
        oxc_span::GetSpan::span(self)
    }
}

/// The places to report, in the order of the files, each with all it is trusted with.
type Places<'n> = BTreeMap<(&'n str, u32), (Candidate, Vec<Trust>)>;

fn places<'n>(listed: &[(usize, &'n str)], found: Vec<Candidate>) -> Places<'n> {
    let names: HashMap<usize, &str> = listed.iter().copied().collect();
    let mut places = Places::new();
    for candidate in found {
        let Some(relative) = names.get(&candidate.place.0) else {
            continue;
        };
        let trusts = candidate.trusts.clone();
        let entry = places.entry((relative, candidate.place.1.start));
        entry.or_insert_with(|| (candidate, Vec::new())).1.extend(trusts);
    }
    places
}

/// A decoding call to report, under its name, and what it is trusted with.
struct Row<'t> {
    candidate: Candidate,
    name: String,
    trust: &'t Trust,
}

fn row(module: &Module, relative: &str, row: &Row) -> Value {
    let lines = LineTable::of(module.text);
    let start = row.candidate.place.1.start;
    let at = (
        lines.line(start) as usize,
        lines.column_utf16(module.text, start) as usize + 1,
    );
    let mut data = Map::new();
    data.insert("subject".to_string(), json!(row.name));
    report::finding(relative, COMMAND, at, None, &message(&row.candidate, row.trust), data)
}

pub fn findings(project: &Project, listed: &[(usize, &str)], found: Vec<Candidate>) -> Vec<Value> {
    let mut counts: HashMap<(&str, String), usize> = HashMap::new();
    let rows = places(listed, found)
        .into_iter()
        .filter_map(|((relative, _), (candidate, trusts))| {
            let module = &project.modules[candidate.place.0];
            let mut name = subject(module, candidate.place.1);
            let count = counts.entry((relative, name.clone())).or_default();
            *count += 1;
            if *count > 1 {
                name = format!("{name}#{count}");
            }
            let trust = gravest(&trusts)?;
            Some(row(module, relative, &Row { candidate, name, trust }))
        });
    rows.collect()
}
