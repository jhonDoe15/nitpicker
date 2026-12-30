//! `isSetToFalsy`: whether `""`, `0` or `false` is written to a symbol somewhere in the project, as a property of
//! an object literal, by assignment, or as a call argument. The places that can write are found by syntax once
//! per run, on the compiler's trees; the compiler resolves only those that write a property of the symbol's
//! name, and the calls only when the symbol is not a plain member.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::descendants_of;
use crate::typescript::rules::program_index::{each_file, project_sources};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

const MEMBER_DECLARATIONS: [u32; 3] = [k::PROPERTY_SIGNATURE, k::PROPERTY_DECLARATION, k::PROPERTY_ASSIGNMENT];

static NO_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\s\S]").expect("pattern"));

/// A property of an object literal (its name, the literal and its plain key) or the member an assignment writes.
struct Named {
    name: String,
    literal: Option<(String, Option<String>)>,
}

struct Call {
    call: String,
    falsy: Vec<usize>,
}

/// The places that can write, as the syntax alone shows them.
#[derive(Default)]
struct Writes {
    named: HashMap<String, Vec<Named>>,
    unnamed: Vec<Named>,
    calls: Vec<Call>,
}

/// The declarations of the parameters that some call gives a falsy literal. They follow from the program alone, so one
/// session resolves the calls for all of them.
struct GivenByCalls(HashSet<String>);

#[derive(Default)]
pub struct FalsySites {
    writes: Option<Arc<Writes>>,
    resolved: HashSet<String>,
    has_unnamed: bool,
    calls: Option<Arc<GivenByCalls>>,
    sites: HashSet<String>,
}

/// `Number(text) === 0` of a numeric literal's text.
fn is_zero(text: &str) -> bool {
    let digits = text.replace('_', "");
    let lower = digits.to_ascii_lowercase();
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            return u128::from_str_radix(rest, radix) == Ok(0);
        }
    }
    lower.parse::<f64>() == Ok(0.0)
}

/// The kinds `Writes::collect` reads.
const WRITES: [u32; 4] = [
    k::PROPERTY_ASSIGNMENT,
    k::BINARY_EXPRESSION,
    k::CALL_EXPRESSION,
    k::NEW_EXPRESSION,
];

fn is_falsy_literal(node: &At) -> bool {
    match node.kind() {
        k::STRING_LITERAL | k::NO_SUBSTITUTION_TEMPLATE_LITERAL => node.text().is_some_and(|text| text.is_empty()),
        k::NUMERIC_LITERAL => node.text().is_some_and(|text| is_zero(&text)),
        kind => kind == k::FALSE_KEYWORD,
    }
}

fn property_name(name: &At) -> Option<String> {
    name.text().filter(|_| {
        matches!(
            name.kind(),
            k::IDENTIFIER | k::STRING_LITERAL | k::NO_SUBSTITUTION_TEMPLATE_LITERAL
        )
    })
}

fn assigned_member(node: &At) -> Option<At> {
    let writes = node
        .child("operatorToken")
        .is_some_and(|operator| operator.is(k::EQUALS_TOKEN))
        && node.child("right").is_some_and(|right| is_falsy_literal(&right));
    node.child("left")
        .filter(|left| writes && left.is(k::PROPERTY_ACCESS_EXPRESSION))?
        .child("name")
}

impl Writes {
    fn keep(&mut self, key: Option<String>, node: Named) {
        match key {
            Some(key) => self.named.entry(key).or_default().push(node),
            None => self.unnamed.push(node),
        }
    }

    /// `collect`.
    fn collect(&mut self, node: &At) {
        match node.kind() {
            k::PROPERTY_ASSIGNMENT => {
                let (Some(name), Some(literal)) = (node.child("name"), node.parent()) else {
                    return;
                };
                if node
                    .child("initializer")
                    .is_some_and(|initializer| is_falsy_literal(&initializer))
                {
                    let key = property_name(&name);
                    self.keep(
                        key.clone(),
                        Named {
                            name: name.handle(),
                            literal: Some((literal.handle(), key)),
                        },
                    );
                }
            }
            k::BINARY_EXPRESSION => {
                if let Some(name) = assigned_member(node) {
                    self.keep(
                        name.text(),
                        Named {
                            name: name.handle(),
                            literal: None,
                        },
                    );
                }
            }
            k::CALL_EXPRESSION | k::NEW_EXPRESSION => {
                let arguments = node.listed("arguments");
                let falsy: Vec<usize> = arguments
                    .iter()
                    .enumerate()
                    .filter(|(_, argument)| is_falsy_literal(argument))
                    .map(|(index, _)| index)
                    .collect();
                if !falsy.is_empty() {
                    self.calls.push(Call {
                        call: node.handle(),
                        falsy,
                    });
                }
            }
            _ => {}
        }
    }

    /// `candidatesIn`.
    fn of(types: &mut Types) -> Writes {
        let mut writes = Writes::default();
        let files = project_sources(types, &NO_FILE);
        each_file(types, &files, |_, root| {
            for node in descendants_of(&root, &WRITES) {
                writes.collect(&node);
            }
        });
        writes
    }
}

impl FalsySites {
    fn record(&mut self, symbol: Option<&Symbol>) {
        self.sites.extend(
            symbol
                .into_iter()
                .flat_map(|symbol| symbol.declarations.iter().cloned()),
        );
    }

    /// `resolveAll`: the symbols the names stand for, and the properties the literals' contextual types give them.
    fn resolve_all(&mut self, types: &mut Types, nodes: &[Named]) {
        let names: Vec<String> = nodes.iter().map(|node| node.name.clone()).collect();
        let symbols = types.session.symbols_at(&names);
        for symbol in types.answered(symbols) {
            self.record(symbol.as_ref());
        }
        let keyed: Vec<(&String, &String)> = nodes
            .iter()
            .filter_map(|node| node.literal.as_ref())
            .filter_map(|(literal, key)| Some((literal, key.as_ref()?)))
            .collect();
        let literals: Vec<&str> = keyed.iter().map(|(literal, _)| literal.as_str()).collect();
        let contextual = types.session.contextual_types(&literals);
        for ((_, key), kind) in keyed.iter().zip(types.answered(contextual)) {
            let property = kind
                .and_then(|kind| types.non_nullable(&kind))
                .and_then(|kind| types.property(&kind, key));
            self.record(property.as_deref());
        }
    }

    /// `resolveNamed`.
    fn resolve_named(&mut self, types: &mut Types, writes: &Writes, name: &str) {
        if self.resolved.insert(name.to_string())
            && let Some(nodes) = writes.named.get(name)
        {
            self.resolve_all(types, nodes);
        }
        if !std::mem::replace(&mut self.has_unnamed, true) {
            self.resolve_all(types, &writes.unnamed);
        }
    }

    fn holds(&self, declaration: &String) -> bool {
        let by_calls = || self.calls.as_ref().is_some_and(|calls| calls.0.contains(declaration));
        self.sites.contains(declaration) || by_calls()
    }
}

impl GivenByCalls {
    /// `resolveCalls`.
    fn of(types: &mut Types, calls: &[Call]) -> GivenByCalls {
        let mut declarations = HashSet::new();
        let handles: Vec<&str> = calls.iter().map(|call| call.call.as_str()).collect();
        let signatures = types.session.resolved_signatures(&handles);
        for (call, signature) in calls.iter().zip(types.answered(signatures)) {
            let parameters = signature.map_or_default(|signature| types.parameters_of(&signature));
            let given = call.falsy.iter().filter_map(|index| parameters.get(*index));
            declarations.extend(given.flat_map(|parameter| parameter.declarations.iter().cloned()));
        }
        GivenByCalls(declarations)
    }
}

fn is_member_declaration(declaration: &str) -> bool {
    parse_handle(declaration).is_some_and(|(_, kind, _)| MEMBER_DECLARATIONS.contains(&kind))
}

/// `isSetToFalsy`.
pub fn is_set_to_falsy(types: &mut Types, symbol: Option<&Symbol>) -> bool {
    let Some(symbol) = symbol.filter(|symbol| !symbol.declarations.is_empty()) else {
        return false;
    };
    let mut index: FalsySites = types.take_store();
    let writes = match &index.writes {
        Some(writes) => Arc::clone(writes),
        None => types.common(0, Writes::of),
    };
    index.writes = Some(Arc::clone(&writes));
    index.resolve_named(types, &writes, &symbol.name);
    if !symbol
        .declarations
        .iter()
        .all(|declaration| is_member_declaration(declaration))
    {
        let calls = index.calls.take();
        index.calls = Some(calls.unwrap_or_else(|| types.common(0, |types| GivenByCalls::of(types, &writes.calls))));
    }
    let found = symbol.declarations.iter().any(|declaration| index.holds(declaration));
    if types.refused.is_none() {
        types.put_store(index);
    }
    found
}
