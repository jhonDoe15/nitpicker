//! `sequelize-associations.mts`: the `hasMany` associations a project declares, by a call or by a decorator.
use crate::engine::encoding::read_typescript;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::tables::kind as k;

fn source_of(node: &At) -> &str {
    node.table.node_text(node.index)
}

fn as_name(options: &At) -> Option<String> {
    let property = options.listed("properties").into_iter().find(|property| {
        property.is(k::PROPERTY_ASSIGNMENT) && property.child("name").is_some_and(|name| source_of(&name) == "as")
    })?;
    property
        .child("initializer")
        .filter(|value| value.is(k::STRING_LITERAL))?
        .text()
}

/// `Owner.hasMany(Target, { as: 'name' })`.
fn called_association(node: &At) -> Option<(String, String)> {
    let callee = node
        .child("expression")
        .filter(|callee| node.is(k::CALL_EXPRESSION) && callee.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    if callee.child("name")?.identifier().as_deref() != Some("hasMany") {
        return None;
    }
    let owner = callee.child("expression")?.identifier()?;
    let arguments = node.listed("arguments");
    let options = arguments
        .get(1)
        .filter(|options| options.is(k::OBJECT_LITERAL_EXPRESSION))?;
    Some((owner, as_name(options)?))
}

/// `@HasMany(() => Target) name` in the class of the owner.
fn decorated_association(node: &At) -> Option<(String, String)> {
    let decorated = node.is(k::PROPERTY_DECLARATION)
        && node.listed("modifiers").iter().any(|modifier| {
            modifier.is(k::DECORATOR)
                && modifier
                    .child("expression")
                    .filter(|call| call.is(k::CALL_EXPRESSION))
                    .and_then(|call| call.child("expression"))
                    .and_then(|callee| callee.identifier())
                    .as_deref()
                    == Some("HasMany")
        });
    if !decorated {
        return None;
    }
    let owner = node.parent()?.child("name")?.identifier()?;
    Some((owner, source_of(&node.child("name")?).to_string()))
}

fn declares(types: &mut Types, file: &str, owner: &str, name: &str) -> bool {
    let Some(table) = types.table_of(file) else {
        return false;
    };
    let mut pending = vec![At {
        table,
        path: file.into(),
        index: 1,
    }];
    while let Some(node) = pending.pop() {
        let found = called_association(&node).or_else(|| decorated_association(&node));
        if found.is_some_and(|(by, association)| by == owner && association == name) {
            return true;
        }
        pending.extend(node.children());
    }
    false
}

fn may_declare(file: &str, name: &str) -> bool {
    !is_declaration_file(file)
        && !file.contains("/node_modules/")
        && read_typescript(file)
            .is_ok_and(|text| (text.contains("hasMany") || text.contains("HasMany")) && text.contains(name))
}

pub fn is_has_many(types: &mut Types, owner: &str, name: &str) -> bool {
    let files = types.program_files();
    files
        .iter()
        .any(|file| may_declare(file, name) && declares(types, file, owner, name))
}
