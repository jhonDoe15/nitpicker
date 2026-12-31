//! One finding per decoding call, known by the method, function or route around it.
use super::COMMAND;
use super::judge::{Candidate, Kind, Trust};
use crate::engine::report;
use crate::typescript::lines::LineTable;
use crate::typescript::value_flow::{Module, Project, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Span};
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

fn subject(module: &Module, place: Span) -> String {
    let nodes = module.semantic.nodes();
    let inside = |span: Span| span.start <= place.start && place.end <= span.end;
    let innermost = nodes
        .iter()
        .filter(|node| matches!(node.kind(), AstKind::CallExpression(call) if call.span == place))
        .map(|node| node.id())
        .next();
    let Some(at) = innermost.or_else(|| {
        let found = nodes.iter().find(|node| inside(node.kind().span_of()));
        found.map(|node| node.id())
    }) else {
        return String::new();
    };
    let mut method = None;
    for above in nodes.ancestor_ids(at) {
        let kind = nodes.kind(above);
        if let Some(found) = route(kind) {
            return found;
        }
        match kind {
            AstKind::MethodDefinition(found) => method = key_name(&found.key),
            AstKind::Class(class) if method.is_some() => {
                let class = class.id.as_ref().map(|id| id.name.to_string()).unwrap_or_default();
                return format!("{class}.{}", method.unwrap_or_default());
            }
            AstKind::Function(function) => {
                if let Some(id) = &function.id {
                    return id.name.to_string();
                }
            }
            AstKind::VariableDeclarator(declarator)
                if declarator.init.as_ref().is_some_and(|init| {
                    matches!(
                        init,
                        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                    )
                }) =>
            {
                if let Some(id) = declarator.id.get_binding_identifier() {
                    return id.name.to_string();
                }
            }
            _ => {}
        }
    }
    method.unwrap_or_default()
}

trait SpanOf {
    fn span_of(&self) -> Span;
}

impl SpanOf for AstKind<'_> {
    fn span_of(&self) -> Span {
        oxc_span::GetSpan::span(self)
    }
}

pub fn findings(project: &Project, listed: &[(usize, &str)], found: Vec<Candidate>) -> Vec<Value> {
    let names: HashMap<usize, &str> = listed.iter().copied().collect();
    let mut places: BTreeMap<(&str, u32), (Candidate, Vec<Trust>)> = BTreeMap::new();
    for candidate in found {
        let Some(relative) = names.get(&candidate.place.0) else {
            continue;
        };
        let trusts = candidate.trusts.clone();
        let entry = places.entry((relative, candidate.place.1.start));
        entry.or_insert_with(|| (candidate, Vec::new())).1.extend(trusts);
    }
    let mut counts: HashMap<(&str, String), usize> = HashMap::new();
    let rows = places
        .into_iter()
        .filter_map(|((relative, start), (candidate, trusts))| {
            let module = &project.modules[candidate.place.0];
            let lines = LineTable::of(module.text);
            let at = (
                lines.line(start) as usize,
                lines.column_utf16(module.text, start) as usize + 1,
            );
            let mut name = subject(module, candidate.place.1);
            let count = counts.entry((relative, name.clone())).or_default();
            *count += 1;
            if *count > 1 {
                name = format!("{name}#{count}");
            }
            let mut data = Map::new();
            data.insert("subject".to_string(), json!(name));
            let said = message(&candidate, gravest(&trusts)?);
            Some(report::finding(relative, COMMAND, at, None, &said, data))
        });
    rows.collect()
}
