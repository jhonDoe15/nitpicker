use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression, PropertyKey};
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Default)]
pub struct Whole {
    fields: HashSet<String>,
    columns: HashSet<(String, String)>,
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    key.static_name().and_then(|name| name.as_str().map(String::from))
}

fn singular(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    lower.strip_suffix('s').unwrap_or(&lower).to_string()
}

impl Whole {
    pub fn add(&mut self, other: Whole) {
        self.fields.extend(other.fields);
        self.columns.extend(other.columns);
    }

    pub fn has(&self, owner: Option<&str>, field: &str) -> bool {
        self.fields.contains(field)
            || self
                .columns
                .iter()
                .any(|(table, column)| column == field && owner.is_none_or(|owner| singular(owner) == *table))
                && owner.is_some()
    }
}

pub fn whole(nodes: &Nodes) -> Whole {
    let mut whole = Whole {
        fields: listed(nodes),
        ..Whole::default()
    };
    for node in nodes.semantic.nodes().iter() {
        match node.kind() {
            AstKind::ObjectProperty(property) => {
                let Some(name) = key_name(&property.key) else { continue };
                if is_integer_schema(nodes.text(property.value.span())) {
                    whole.fields.insert(name);
                }
            }
            AstKind::PropertyDefinition(property) => {
                let Some(name) = key_name(&property.key) else { continue };
                let is_whole = property.decorators.iter().any(|decorator| {
                    let text = nodes.text(decorator.span);
                    text.starts_with("@IsInt") || text.starts_with("@Column") && is_integer_type(text)
                });
                if is_whole {
                    whole.fields.insert(name);
                }
            }
            AstKind::CallExpression(call) => {
                let Expression::Identifier(table) = &call.callee else {
                    continue;
                };
                if !table.name.ends_with("Table") {
                    continue;
                }
                columns(nodes, &call.arguments, &mut whole);
            }
            _ => {}
        }
    }
    whole
}

fn listed(nodes: &Nodes) -> HashSet<String> {
    let mut written: HashMap<String, (usize, bool)> = HashMap::new();
    for node in nodes.semantic.nodes().iter() {
        let AstKind::ObjectProperty(property) = node.kind() else {
            continue;
        };
        let Some(name) = key_name(&property.key) else { continue };
        let (literals, other) = written.entry(name.clone()).or_default();
        match property.value.without_parentheses() {
            Expression::NumericLiteral(number) if number.value.fract() == 0.0 => *literals += 1,
            Expression::StaticMemberExpression(member) if member.property.name.as_str() == name => {}
            _ => *other = true,
        }
    }
    written
        .into_iter()
        .filter(|(_, (literals, other))| *literals > 1 && !other)
        .map(|(name, _)| name)
        .collect()
}

fn columns(nodes: &Nodes, arguments: &[Argument], whole: &mut Whole) {
    let (Some(Expression::StringLiteral(table)), Some(Expression::ObjectExpression(object))) = (
        arguments.first().and_then(Argument::as_expression),
        arguments.get(1).and_then(Argument::as_expression),
    ) else {
        return;
    };
    let table = singular(table.value.as_str().unwrap_or_default());
    for property in &object.properties {
        if let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property
            && let Some(name) = key_name(&property.key)
        {
            let kind = nodes.text(property.value.span());
            if ["integer(", "int(", "serial(", "smallint(", "bigint("]
                .iter()
                .any(|start| kind.starts_with(start))
            {
                whole.columns.insert((table.clone(), name));
            }
        }
    }
}

fn is_integer_type(text: &str) -> bool {
    ["'int'", "'integer'", "'bigint'", "'smallint'", "\"int\"", "\"integer\""]
        .iter()
        .any(|kind| text.contains(kind))
}

fn is_integer_schema(text: &str) -> bool {
    let schema = ["z.", "yup.", "v.", "Joi.", "zod."]
        .iter()
        .any(|start| text.starts_with(start));
    schema
        && [".int()", "z.int(", ".integer()", "v.integer()"]
            .iter()
            .any(|sign| text.contains(sign))
}

pub fn prisma(file: &Path) -> Whole {
    let mut whole = Whole::default();
    let schema = file
        .ancestors()
        .skip(1)
        .map(|folder| folder.join("prisma/schema.prisma"))
        .find(|path| path.is_file());
    let Some(text) = schema.and_then(|path| crate::engine::encoding::read_typescript(path).ok()) else {
        return whole;
    };
    let mut model = String::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next()) {
            (Some("model"), Some(name)) => model = singular(name),
            (Some(field), Some("Int" | "Int?" | "BigInt" | "BigInt?")) if !model.is_empty() => {
                whole.columns.insert((model.clone(), field.to_string()));
            }
            _ => {}
        }
    }
    whole
}
