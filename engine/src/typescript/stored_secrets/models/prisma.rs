//! The models of a `*.prisma` schema.
use super::{Column, Model, Models, Relation};
use crate::typescript::stored_secrets::value::Library;

/// The name and the lines of every `model` block.
fn blocks(schema: &str) -> Vec<(&str, Vec<&str>)> {
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut inside = false;
    for line in schema
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default().trim())
    {
        if let Some(rest) = line.strip_prefix("model ") {
            let name = rest.split(['{', ' ']).next().unwrap_or_default();
            found.push((name, Vec::new()));
            inside = true;
        } else if line.starts_with('}') {
            inside = false;
        } else if inside
            && !line.is_empty()
            && !line.starts_with('@')
            && let Some((_, lines)) = found.last_mut()
        {
            lines.push(line);
        }
    }
    found
}

/// A field of a model: a relation when its type is a model, else a column.
fn field(model: &mut Model, line: &str, is_model: impl Fn(&str) -> bool) {
    let mut parts = line.split_whitespace();
    let (Some(field), Some(kind)) = (parts.next(), parts.next()) else {
        return;
    };
    let target = kind.trim_end_matches(['?', ']', '[']);
    if is_model(target) {
        let (field, target) = (field.to_string(), target.to_string());
        model.relate(Relation {
            field,
            target,
            many: kind.ends_with("[]"),
        });
    } else {
        model.columns.push(Column {
            name: field.to_string(),
            ..Column::default()
        });
    }
}

pub fn read(schema: &str, models: &mut Models) {
    let blocks = blocks(schema);
    let is_model = |name: &str| blocks.iter().any(|(known, _)| *known == name);
    for (name, lines) in &blocks {
        let mut model = Model::new(name, Library::Prisma);
        for line in lines {
            field(&mut model, line, is_model);
        }
        models.add(model);
    }
}
