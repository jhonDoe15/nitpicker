use super::Listing;
use crate::engine::Language;
use crate::engine::source::{SourceFile, named_children, walk};
use crate::helpers::{Declared, Source, Traits, Visibility};
use crate::rust::{Rust, attributes, is_test};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

fn uses(file: &SourceFile, node: Node, prefix: &str, source: &mut Source) {
    let joined = |part: &str| {
        if prefix.is_empty() {
            part.to_string()
        } else {
            format!("{prefix}::{part}")
        }
    };
    match node.kind() {
        "use_declaration" => {
            if let Some(argument) = node.child_by_field_name("argument") {
                uses(file, argument, prefix, source);
            }
        }
        "scoped_use_list" => {
            let path = node
                .child_by_field_name("path")
                .map_or_else(String::new, |path| joined(file.text_of(path)));
            if let Some(list) = node.child_by_field_name("list") {
                for item in named_children(list) {
                    uses(file, item, &path, source);
                }
            }
        }
        "use_list" => named_children(node)
            .into_iter()
            .for_each(|item| uses(file, item, prefix, source)),
        "use_wildcard" => source.unresolved = true,
        "use_as_clause" => {
            let path = node.child_by_field_name("path").map(|path| joined(file.text_of(path)));
            let alias = node
                .child_by_field_name("alias")
                .map(|alias| file.text_of(alias).to_string());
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

fn public(file: &SourceFile, item: Node) -> Option<Visibility> {
    let written = named_children(item)
        .into_iter()
        .find(|child| child.kind() == "visibility_modifier");
    written.map(|node| match file.text_of(node) {
        "pub" => Visibility::Public,
        "pub(crate)" => Visibility::Package,
        _ => Visibility::Restricted,
    })
}

fn conditional(marks: &[&str]) -> bool {
    marks.iter().any(|mark| mark.contains("cfg") && !mark.contains("test"))
}

/// What the items around a function say about it.
struct Around<'f> {
    visibility: Visibility,
    test: bool,
    variant: bool,
    instance: bool,
    owner: Vec<&'f str>,
}

/// Reads the items a function sits in; none for a function in another function.
fn around<'f>(file: &'f SourceFile, item: Node, seen: &Seen) -> Option<Around<'f>> {
    let mut found = Around {
        visibility: public(file, item).unwrap_or(Visibility::File),
        test: seen.test_file,
        variant: false,
        instance: false,
        owner: Vec::new(),
    };
    let mut hidden = false;
    let mut at = Some(item);
    while let Some(node) = at {
        let marks = attributes(file, node);
        found.test |= is_test(&marks);
        found.variant |= conditional(&marks);
        match node.kind() {
            "impl_item" => {
                found.instance |= node.child_by_field_name("trait").is_some();
                let kind = node.child_by_field_name("type").map(|kind| file.text_of(kind));
                hidden |= kind.is_some_and(|kind| !seen.public_types.contains(kind.split('<').next().unwrap_or(kind)));
                found.owner.extend(kind);
            }
            "trait_item" => found.instance = true,
            "mod_item" => {
                let name = node.child_by_field_name("name");
                found.owner.extend(name.map(|name| file.text_of(name)));
                if public(file, node).is_none() {
                    hidden |= found.visibility != Visibility::Public;
                    found.visibility = Visibility::File;
                }
            }
            "function_item" if node != item => return None,
            _ => {}
        }
        at = crate::engine::source::parent(node);
    }
    if hidden {
        found.visibility = Visibility::Restricted;
    }
    found.owner.reverse();
    Some(found)
}

/// Whether attributes tie an item to something outside the code that calls it.
fn wired(marks: &[&str]) -> bool {
    let plain = ["#[inline", "#[must_use", "#[doc", "#[allow"];
    !marks
        .iter()
        .all(|mark| plain.iter().any(|known| mark.starts_with(known)))
}

fn declared(file: &SourceFile, item: Node, unit: String, seen: &Seen) -> Option<Declared> {
    let name = file.text_of(item.child_by_field_name("name")?).to_string();
    let around = around(file, item, seen)?;
    let parameters = item.child_by_field_name("parameters")?;
    let bound = named_children(parameters)
        .iter()
        .any(|child| child.kind() == "self_parameter");
    let head = &file.text[item.start_byte()..parameters.start_byte()];
    let traits = Traits {
        test: around.test,
        variant: around.variant,
        instance: around.instance || bound,
        generator: false,
        generic: item.child_by_field_name("type_parameters").is_some(),
        is_async: head.split_whitespace().any(|word| word == "async"),
        wired: wired(&attributes(file, item)),
        identity: matches!(name.as_str(), "eq" | "hash" | "fmt" | "cmp"),
        generated: file.text.lines().take(5).any(|line| line.contains("@generated")),
        guard: None,
    };
    Some(Declared {
        unit,
        line: item.start_position().row as u32 + 1,
        name,
        visibility: around.visibility,
        exported_as: Vec::new(),
        owner: (!around.owner.is_empty()).then(|| around.owner.join("::")),
        traits,
        extra: signature(file, item),
    })
}

fn signature(file: &SourceFile, item: Node) -> String {
    let own = named_children(item)
        .into_iter()
        .filter(|part| matches!(part.kind(), "type_parameters" | "where_clause"));
    let mut found: Vec<&str> = own.map(|part| file.text_of(part)).collect();
    let written = file.text_of(item);
    let itself = written
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .any(|word| word == "Self");
    let mut at = crate::engine::source::parent(item);
    while let Some(node) = at {
        if node.kind() == "impl_item" {
            let bounds = named_children(node)
                .into_iter()
                .filter(|part| part.kind() == "where_clause");
            let fields = ["type_parameters", "type", "trait"].into_iter();
            let fields = fields.filter(|field| itself || *field == "type_parameters");
            let parts = fields.filter_map(|field| node.child_by_field_name(field)).chain(bounds);
            found.extend(parts.map(|part| file.text_of(part)));
        }
        at = crate::engine::source::parent(node);
    }
    found.join(" ")
}

fn declare(file: &SourceFile, node: Node, module: &str, source: &mut Source) {
    if let Some(name) = node.child_by_field_name("name").map(|name| file.text_of(name)) {
        source.origins.insert(name.to_string(), format!("{module}::{name}"));
    }
}

struct Seen {
    test_file: bool,
    public_types: HashSet<String>,
}

fn private_methods(file: &SourceFile, item: Node) -> Vec<String> {
    let private = |named: &str| {
        let traits = |node: &Node| node.kind() == "trait_item" && public(file, *node) != Some(Visibility::Public);
        let mut siblings = crate::engine::source::parent(item)
            .map_or_default(named_children)
            .into_iter();
        siblings.any(|node| {
            traits(&node)
                && node
                    .child_by_field_name("name")
                    .is_some_and(|it| file.text_of(it) == named)
        })
    };
    let hidden = match item.kind() {
        "trait_item" => public(file, item) != Some(Visibility::Public),
        _ => item
            .child_by_field_name("trait")
            .is_some_and(|found| private(file.text_of(found))),
    };
    let Some(body) = item.child_by_field_name("body").filter(|_| hidden) else {
        return Vec::new();
    };
    let methods = named_children(body)
        .into_iter()
        .filter(|child| child.kind().starts_with("function"));
    methods
        .filter_map(|method| method.child_by_field_name("name"))
        .map(|name| file.text_of(name).to_string())
        .collect()
}

pub fn read(listing: &Listing, name: &str, text: &str) -> Result<Source, String> {
    let path = listing.project.join(name);
    let file = crate::engine::runner::parse(&path, &Rust).ok_or("cannot read")?;
    if Rust.broken(&file) || !crate::engine::guard::within_limit(&file.tree) {
        return Err("syntax error".to_string());
    }
    let module = crate::rust::crates::module_name(&path).unwrap_or_else(|| name.trim_end_matches(".rs").to_string());
    let test_file = name.starts_with("tests/") || name.contains("/tests/") || name.contains("/benches/");
    let mut source = Source {
        file: name.to_string(),
        text: text.to_string(),
        space: module.clone(),
        language: "rust",
        test: test_file,
        ..Source::default()
    };
    let mut seen = Seen {
        test_file,
        public_types: HashSet::new(),
    };
    let mut functions = Vec::new();
    walk(file.tree.root_node(), |node| match node.kind() {
        "mod_item" => {
            if let Some(found) = node.child_by_field_name("name") {
                let written = public(&file, node).unwrap_or(Visibility::File);
                if !conditional(&attributes(&file, node)) {
                    source.modules.insert(file.text_of(found).to_string(), written);
                }
            }
        }
        "use_declaration" => uses(&file, node, "", &mut source),
        "function_item" => functions.push(node),
        "trait_item" | "type_item" if node.child_by_field_name("body").is_none() || node.kind() == "trait_item" => {
            declare(&file, node, &module, &mut source);
            if node.kind() == "trait_item" {
                source.members.extend(private_methods(&file, node));
            }
        }
        "struct_item" | "enum_item" | "union_item" => {
            declare(&file, node, &module, &mut source);
            let found = node
                .child_by_field_name("name")
                .filter(|_| public(&file, node) == Some(Visibility::Public));
            seen.public_types
                .extend(found.map(|found| file.text_of(found).to_string()));
        }
        "impl_item" => source.members.extend(private_methods(&file, node)),
        _ => {}
    });
    for origin in source.origins.values_mut() {
        *origin = absolute(origin, &module);
    }
    let starts: HashMap<u32, Node> = functions
        .into_iter()
        .map(|function| (function.start_position().row as u32 + 1, function))
        .collect();
    for unit in crate::rust::units::units(&file, name) {
        let found = unit.start.and_then(|start| starts.get(&start));
        match found.and_then(|function| declared(&file, *function, unit.name.clone(), &seen)) {
            Some(declared) => source.units.push((unit, declared)),
            None => source.others.push(unit),
        }
    }
    Ok(source)
}
