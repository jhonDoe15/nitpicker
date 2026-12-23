use super::Listing;
use crate::engine::Language;
use crate::engine::source::{SourceFile, named_children, walk};
use crate::helpers::{Declared, Source, Traits, Visibility};
use crate::rust::{Rust, is_test};
use std::collections::HashMap;
use tree_sitter::Node;

fn attributes<'f>(file: &'f SourceFile, item: Node) -> Vec<&'f str> {
    let mut found = Vec::new();
    let mut before = item.prev_sibling();
    while let Some(node) = before {
        match node.kind() {
            "attribute_item" => found.push(file.text_of(node)),
            "line_comment" | "block_comment" => {}
            _ => break,
        }
        before = node.prev_sibling();
    }
    found
}

fn uses(file: &SourceFile, node: Node, prefix: &str, source: &mut Source) {
    let joined = |part: &str| if prefix.is_empty() { part.to_string() } else { format!("{prefix}::{part}") };
    match node.kind() {
        "use_declaration" => {
            if let Some(argument) = node.child_by_field_name("argument") {
                uses(file, argument, prefix, source);
            }
        }
        "scoped_use_list" => {
            let path = node.child_by_field_name("path").map_or_else(String::new, |path| joined(file.text_of(path)));
            if let Some(list) = node.child_by_field_name("list") {
                named_children(list).into_iter().for_each(|item| uses(file, item, &path, source));
            }
        }
        "use_list" => named_children(node).into_iter().for_each(|item| uses(file, item, prefix, source)),
        "use_wildcard" => source.unresolved = true,
        "use_as_clause" => {
            let path = node.child_by_field_name("path").map(|path| joined(file.text_of(path)));
            let alias = node.child_by_field_name("alias").map(|alias| file.text_of(alias).to_string());
            if let (Some(path), Some(alias)) = (path, alias) {
                source.origins.insert(alias, path);
            }
        }
        _ => {
            let path = joined(file.text_of(node));
            let name = path.rsplit("::").next().unwrap_or_default().to_string();
            source.origins.insert(name, path);
        }
    }
}

fn absolute(path: &str, module: &str) -> String {
    let package = module.split("::").next().unwrap_or_default();
    let parent = module.rsplit_once("::").map_or(module, |(parent, _)| parent);
    if let Some(rest) = path.strip_prefix("crate::") {
        format!("{package}::{rest}")
    } else if let Some(rest) = path.strip_prefix("super::") {
        format!("{parent}::{rest}")
    } else if let Some(rest) = path.strip_prefix("self::") {
        format!("{module}::{rest}")
    } else {
        path.to_string()
    }
}

fn declared(file: &SourceFile, item: Node, unit: String, test_file: bool) -> Option<Declared> {
    let name = file.text_of(item.child_by_field_name("name")?).to_string();
    let written = named_children(item).into_iter().find(|child| child.kind() == "visibility_modifier");
    let mut visibility = match written.map(|node| file.text_of(node)) {
        Some("pub") => Visibility::Public,
        Some("pub(crate)") => Visibility::Package,
        Some(_) => Visibility::Restricted,
        None => Visibility::File,
    };
    let (mut test, mut variant, mut instance, mut owner) = (test_file, false, false, Vec::new());
    let mut at = Some(item);
    while let Some(node) = at {
        let marks = attributes(file, node);
        test |= is_test(&marks);
        variant |= marks.iter().any(|mark| mark.contains("cfg") && !mark.contains("test"));
        match node.kind() {
            "impl_item" => {
                instance |= node.child_by_field_name("trait").is_some();
                owner.extend(node.child_by_field_name("type").map(|kind| file.text_of(kind)));
            }
            "trait_item" => instance = true,
            "mod_item" => {
                owner.extend(node.child_by_field_name("name").map(|name| file.text_of(name)));
                if !named_children(node).iter().any(|child| child.kind() == "visibility_modifier") {
                    visibility = Visibility::File;
                }
            }
            "function_item" if node != item => return None,
            _ => {}
        }
        at = crate::engine::source::parent(node);
    }
    let parameters = item.child_by_field_name("parameters")?;
    instance |= named_children(parameters).iter().any(|child| child.kind() == "self_parameter");
    owner.reverse();
    let head = &file.text[item.start_byte()..parameters.start_byte()];
    let traits = Traits {
        test,
        variant,
        instance,
        generic: item.child_by_field_name("type_parameters").is_some(),
        is_async: head.split_whitespace().any(|word| word == "async"),
        wired: !attributes(file, item).iter().all(|mark| {
            mark.starts_with("#[inline")
                || mark.starts_with("#[must_use")
                || mark.starts_with("#[doc")
                || mark.starts_with("#[allow")
        }),
        identity: matches!(name.as_str(), "eq" | "hash" | "fmt" | "cmp"),
        generated: file.text.lines().take(5).any(|line| line.contains("@generated")),
        guard: None,
    };
    let owner = (!owner.is_empty()).then(|| owner.join("::"));
    let line = item.start_position().row as u32 + 1;
    Some(Declared { unit, line, name, visibility, exported_as: Vec::new(), owner, traits })
}

pub fn read(listing: &Listing, name: &str, text: &str) -> Result<Source, String> {
    let path = listing.project.join(name);
    let file = crate::engine::runner::parse(&path, &Rust).ok_or("cannot read")?;
    if Rust.broken(&file) || !crate::engine::guard::within_limit(&file.tree) {
        return Err("syntax error".to_string());
    }
    let module = crate::rust::crates::module_name(&path).unwrap_or_else(|| name.trim_end_matches(".rs").to_string());
    let mut source =
        Source { file: name.to_string(), text: text.to_string(), space: module.clone(), ..Source::default() };
    let mut functions = Vec::new();
    walk(file.tree.root_node(), |node| match node.kind() {
        "mod_item" if node.child_by_field_name("body").is_none() => {
            let open = named_children(node).into_iter().find(|child| child.kind() == "visibility_modifier");
            if let Some(found) = node.child_by_field_name("name") {
                let public = open.is_some_and(|written| matches!(file.text_of(written), "pub" | "pub(crate)"));
                source.modules.insert(file.text_of(found).to_string(), public);
            }
        }
        "use_declaration" => uses(&file, node, "", &mut source),
        "function_item" => functions.push(node),
        "const_item" | "static_item" | "struct_item" | "enum_item" | "type_item" | "function_signature_item" => {
            if let Some(found) = node.child_by_field_name("name") {
                let named = file.text_of(found).to_string();
                source.origins.insert(named.clone(), format!("{module}::{named}"));
            }
        }
        _ => {}
    });
    for function in &functions {
        if let Some(found) = function.child_by_field_name("name") {
            let named = file.text_of(found).to_string();
            source.origins.entry(named.clone()).or_insert_with(|| format!("{module}::{named}"));
        }
    }
    for origin in source.origins.values_mut() {
        *origin = absolute(origin, &module);
    }
    let test_file = name.starts_with("tests/") || name.contains("/tests/") || name.contains("/benches/");
    let starts: HashMap<u32, Node> =
        functions.into_iter().map(|function| (function.start_position().row as u32 + 1, function)).collect();
    for unit in crate::rust::units::units(&file, name) {
        let found = unit.start.and_then(|start| starts.get(&start));
        match found.and_then(|function| declared(&file, *function, unit.name.clone(), test_file)) {
            Some(declared) => source.units.push((unit, declared)),
            None => source.others.push(unit),
        }
    }
    Ok(source)
}
