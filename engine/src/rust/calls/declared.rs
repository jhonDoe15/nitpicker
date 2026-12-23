use super::sites::Found;
use super::{Request, Unit};
use crate::context::calls::{Facts, Function, Parameter, ReturnType};
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::rust::crates::Model;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const HARMLESS: &[&str] = &[
    "allow",
    "cfg",
    "clippy",
    "cold",
    "deny",
    "deprecated",
    "doc",
    "expect",
    "inline",
    "must_use",
    "rustfmt",
    "track_caller",
    "warn",
];

pub struct Declared {
    pub path: Option<String>,
    pub name: String,
    pub function: Function,
}

#[derive(Default)]
pub struct Items {
    functions: Vec<Declared>,
    constants: Vec<(String, String)>,
    variants: Vec<String>,
    nested: Vec<String>,
    aliases: Vec<(String, String)>,
    types: Vec<String>,
    reexports: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Table {
    pub list: Vec<Declared>,
    paths: HashMap<String, Vec<usize>>,
    named: HashMap<String, Vec<usize>>,
    pub names: HashSet<String>,
    pub constants: HashMap<String, String>,
    pub variants: HashSet<String>,
    reexports: HashMap<String, String>,
}

const LONGEST_CHAIN: usize = 8;

impl Table {
    pub fn at(&self, path: &str) -> &[usize] {
        let mut path = path;
        for _ in 0..LONGEST_CHAIN {
            if let Some(found) = self.paths.get(path) {
                return found;
            }
            let Some(next) = self.reexports.get(path) else { break };
            path = next;
        }
        &[]
    }

    pub fn named(&self, name: &str) -> &[usize] {
        self.named.get(name).map_or(&[], Vec::as_slice)
    }
}

struct Reader<'a> {
    request: &'a Request<'a>,
    unit: &'a Unit,
    file: &'a SourceFile,
    items: Items,
}

pub fn last_segment(attribute: &str) -> &str {
    let inner = attribute.trim_start_matches(['#', '!', '[', ' ']);
    let path = inner.split(['(', '=', ']', ' ']).next().unwrap_or_default();
    path.split("::").next().unwrap_or_default()
}

fn visibility(file: &SourceFile, item: Node) -> Option<String> {
    let found = named_children(item).into_iter().find(|child| child.kind() == "visibility_modifier")?;
    Some(file.text_of(found).to_string())
}

impl Reader<'_> {
    fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
    }

    fn name(&self, item: Node) -> Option<String> {
        let name = item.child_by_field_name("name")?;
        Some(crate::rust::crates::plain(self.text(name)))
    }

    fn reason(&self, item: Node, name: &str, module: Option<&str>) -> Option<&'static str> {
        let attributes = crate::rust::attributes(self.file, item);
        let modifiers = named_children(item).into_iter().find(|child| child.kind() == "function_modifiers");
        let published = self.request.published.contains(&self.unit.relative);
        let root = module.is_some_and(|module| !module.contains("::"));
        if attributes.iter().any(|attribute| !HARMLESS.contains(&last_segment(attribute))) {
            Some("annotated")
        } else if modifiers.is_some_and(|it| self.text(it).contains("extern")) {
            Some("called from outside Rust")
        } else if (name == "main" && root) || self.request.entries.contains(&self.unit.relative) {
            Some("called by a framework or tool")
        } else if published && visibility(self.file, item).as_deref() == Some("pub") {
            Some("published")
        } else {
            module.is_none().then_some("its module is not found")
        }
    }

    fn function(&mut self, item: Node, module: Option<&str>) {
        let Some(name) = self.name(item) else { return };
        let parameters = item.child_by_field_name("parameters").map(named_children).unwrap_or_default();
        let params = parameters
            .into_iter()
            .filter(|part| part.kind() == "parameter")
            .map(|part| {
                let pattern = part.child_by_field_name("pattern");
                let name = pattern.map_or_else(String::new, |it| self.text(it).to_string());
                Parameter { name, optional: false, rest: false }
            })
            .collect();
        let return_type = item.child_by_field_name("return_type").map(|kind| {
            let text = self.text(kind).to_string();
            let named = matches!(kind.kind(), "type_identifier" | "scoped_type_identifier" | "generic_type");
            ReturnType { text, named, shared: false }
        });
        let modifiers = named_children(item).into_iter().find(|child| child.kind() == "function_modifiers");
        let function = Function {
            file: self.unit.relative.clone(),
            line: item.child_by_field_name("name").map_or(0, |it| it.start_position().row + 1),
            name: name.clone(),
            exported: visibility(self.file, item).is_some(),
            params,
            return_type,
            asynchronous: modifiers.is_some_and(|it| self.text(it).contains("async")),
            incomplete: self.reason(item, &name, module).map(String::from),
            calls: Vec::new(),
        };
        let path = module.map(|module| format!("{module}::{name}"));
        self.items.functions.push(Declared { path, name, function });
    }

    fn variants(&mut self, item: Node, module: &str) {
        let (Some(name), Some(body)) = (self.name(item), item.child_by_field_name("body")) else { return };
        for variant in named_children(body).into_iter().filter(|it| it.kind() == "enum_variant") {
            if let (Some(one), None) = (self.name(variant), variant.child_by_field_name("body")) {
                self.items.variants.push(format!("{module}::{name}::{one}"));
            }
        }
    }

    fn reexports(&mut self, holder: Node, module: &str) {
        let model = Model::of(self.file);
        for (name, path) in crate::rust::crates::imports(self.file, holder) {
            if let Some(target) = model.resolve_type(holder, &path.join("::")) {
                self.items.reexports.push((format!("{module}::{name}"), target));
            }
        }
    }

    fn holder(&mut self, holder: Node, module: Option<&str>) {
        if let Some(module) = module {
            self.reexports(holder, module);
        }
        for item in named_children(holder) {
            match item.kind() {
                "function_item" => self.function(item, module),
                "mod_item" => {
                    if let (Some(name), Some(body)) = (self.name(item), item.child_by_field_name("body")) {
                        let inside = module.map(|module| format!("{module}::{name}"));
                        self.holder(body, inside.as_deref());
                    }
                }
                "const_item" => {
                    let value =
                        item.child_by_field_name("value").and_then(|value| super::values::literal(self.file, value));
                    if let (Some(module), Some(name), Some(value)) = (module, self.name(item), value) {
                        self.items.constants.push((format!("{module}::{name}"), value));
                    }
                }
                "enum_item" => {
                    if let Some(module) = module {
                        self.variants(item, module);
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn of(request: &Request, unit: &Unit, file: &SourceFile) -> Items {
    let mut reader = Reader { request, unit, file, items: Items::default() };
    let root = file.tree.root_node();
    reader.holder(root, unit.module.as_deref());
    let mut items = reader.items;
    walk(root, |node| match node.kind() {
        "function_item" if parent(node).is_some_and(|above| above.kind() == "block") => {
            if let Some(name) = node.child_by_field_name("name") {
                items.nested.push(file.text_of(name).to_string());
            }
        }
        "use_as_clause" => {
            let (path, alias) = (node.child_by_field_name("path"), node.child_by_field_name("alias"));
            if let (Some(path), Some(alias)) = (path, alias) {
                let original = file.text_of(path).rsplit("::").next().unwrap_or_default();
                items.aliases.push((original.to_string(), file.text_of(alias).to_string()));
            }
        }
        "type_identifier" => items.types.push(file.text_of(node).to_string()),
        _ => {}
    });
    items
}

pub fn table(found: Vec<Items>) -> Table {
    let mut table = Table::default();
    let (mut nested, mut aliases) = (HashSet::new(), Vec::new());
    let mut types: HashMap<String, usize> = HashMap::new();
    for items in found {
        table.list.extend(items.functions);
        table.constants.extend(items.constants);
        table.variants.extend(items.variants);
        nested.extend(items.nested);
        table.reexports.extend(items.reexports);
        aliases.extend(items.aliases);
        for name in items.types {
            *types.entry(name).or_insert(0) += 1;
        }
    }
    for (at, declared) in table.list.iter_mut().enumerate() {
        if let Some(path) = &declared.path {
            table.paths.entry(path.clone()).or_default().push(at);
        }
        table.named.entry(declared.name.clone()).or_default().push(at);
        table.names.insert(declared.name.clone());
        if let Some(kind) = &mut declared.function.return_type {
            let bare = kind.text.split('<').next().unwrap_or_default().rsplit("::").next().unwrap_or_default();
            kind.shared = types.get(bare).is_some_and(|times| *times > 1);
        }
    }
    for at in table.paths.values().filter(|same| same.len() > 1).flatten() {
        table.list[*at].function.incomplete.get_or_insert_with(|| "declared more than once".to_string());
    }
    for declared in table.list.iter_mut().filter(|declared| nested.contains(&declared.name)) {
        declared.function.incomplete.get_or_insert_with(|| "declared more than once".to_string());
    }
    for (original, alias) in aliases {
        if table.named.contains_key(&original) {
            table.names.insert(alias);
        }
    }
    table
}

pub fn link(table: Table, found: Vec<Found>, mentioned: &HashMap<String, &'static str>) -> Facts {
    let mut list = table.list;
    let mut library = Vec::new();
    let mut refused: Vec<Option<&'static str>> = vec![None; list.len()];
    for one in found {
        library.extend(one.library);
        for (at, call) in one.calls {
            list[at].function.calls.push(call);
        }
        for (at, reason) in one.refused {
            refused[at] = Some(refused[at].map_or(reason, |known| known.min(reason)));
        }
    }
    let functions = list
        .into_iter()
        .enumerate()
        .map(|(at, declared)| {
            let mut function = declared.function;
            let other = mentioned.get(&declared.name).copied().or(refused[at]);
            function.incomplete = function.incomplete.or_else(|| other.map(String::from));
            let tests_only = !function.calls.is_empty() && function.calls.iter().all(|call| call.test);
            if function.incomplete.is_none() && tests_only {
                function.incomplete = Some("only tests call it".to_string());
            }
            function
        })
        .collect();
    Facts { functions, library }
}
