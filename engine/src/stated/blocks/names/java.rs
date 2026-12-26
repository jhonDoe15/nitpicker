use crate::engine::source::{SourceFile, named_children};
use crate::stated::blocks::parts::{At, Kind};
use crate::stated::blocks::source::{Block, Source};
use std::collections::{BTreeSet, HashMap};

const LANGUAGE: &[&str] = &[
    "ArithmeticException",
    "Boolean",
    "Byte",
    "CharSequence",
    "Character",
    "Class",
    "ClassCastException",
    "ClassLoader",
    "ClassNotFoundException",
    "CloneNotSupportedException",
    "Comparable",
    "Double",
    "Enum",
    "Error",
    "Exception",
    "Float",
    "IllegalArgumentException",
    "IllegalStateException",
    "IndexOutOfBoundsException",
    "Integer",
    "InterruptedException",
    "Iterable",
    "Long",
    "Math",
    "NoSuchFieldException",
    "NoSuchMethodException",
    "NullPointerException",
    "Number",
    "NumberFormatException",
    "Object",
    "Override",
    "Process",
    "Runnable",
    "Runtime",
    "RuntimeException",
    "SecurityException",
    "Short",
    "StackTraceElement",
    "String",
    "StringBuffer",
    "StringBuilder",
    "System",
    "Thread",
    "ThreadLocal",
    "Throwable",
    "UnsupportedOperationException",
    "Void",
];

const INNER: &[Kind] = &[
    Kind::Function,
    Kind::DeclaredFunction,
    Kind::Class,
    Kind::Block,
    Kind::Case,
    Kind::Default,
];

struct Scope<'s, 't> {
    source: &'s Source<'t>,
    file: &'s str,
    imports: HashMap<&'t str, &'t str>,
    elsewhere: String,
    declared: BTreeSet<&'t str>,
    bindings: HashMap<(At, &'t str), (At, At)>,
}

fn bindings<'t>(source: &Source<'t>) -> HashMap<(At, &'t str), (At, At)> {
    let tree = &source.tree;
    let mut found = HashMap::new();
    for binding in (0..tree.len()).filter(|at| tree.kind(*at) == Kind::Binding) {
        let mut child = binding;
        for up in tree.above(binding) {
            let list = tree.is(up, &[Kind::Block, Kind::Case, Kind::Default]);
            if !list || tree.is(child, &[Kind::Declaration, Kind::If]) {
                found.entry((up, source.written(binding))).or_insert((child, binding));
            }
            if tree.is(child, INNER) {
                break;
            }
            child = up;
        }
    }
    found
}

fn uppercase(name: &str) -> bool {
    name.starts_with(|first: char| first.is_uppercase())
}

impl<'s, 't> Scope<'s, 't> {
    fn of(path: &'s str, file: &'t SourceFile, source: &'s Source<'t>) -> Scope<'s, 't> {
        let (mut imports, mut elsewhere) = (HashMap::new(), Vec::new());
        for node in named_children(file.tree.root_node()) {
            let written = file.text_of(node).trim_end_matches(';').trim_end();
            let full = written.rsplit(char::is_whitespace).next().unwrap_or(written);
            match (node.kind(), full.rsplit_once('.')) {
                ("package_declaration", _) => elsewhere.push(full),
                ("import_declaration", Some((_, "*"))) => elsewhere.push(full),
                ("import_declaration", Some((_, name))) => {
                    imports.insert(name, full);
                }
                _ => {}
            }
        }
        elsewhere.sort_unstable();
        elsewhere.dedup();
        let names = (0..source.tree.len()).filter(|at| source.tree.kind(*at) == Kind::Declared);
        let declared = names.map(|at| source.written(at)).collect();
        Scope {
            source,
            file: path,
            imports,
            elsewhere: elsewhere.join(" "),
            declared,
            bindings: bindings(source),
        }
    }

    fn type_name(&self, name: &str) -> String {
        if let Some(full) = self.imports.get(name) {
            return (*full).to_string();
        }
        if self.declared.contains(name) {
            return format!("{}#{name}", self.file);
        }
        if LANGUAGE.contains(&name) {
            name.to_string()
        } else {
            format!("{}#{name}", self.elsewhere)
        }
    }

    fn resolved(&self, written: &str) -> String {
        let (mut out, mut rest, mut inside) = (String::new(), written, false);
        while let Some(first) = rest.chars().next() {
            let word = |character: char| character == '_' || character == '$' || character.is_alphanumeric();
            let length = rest
                .find(|character| !word(character))
                .unwrap_or(rest.len())
                .max(first.len_utf8());
            let (token, after) = rest.split_at(length);
            if uppercase(token) && !inside {
                out.push_str(&self.type_name(token));
            } else if !first.is_whitespace() {
                out.push_str(token);
            }
            inside = first == '.' || inside && first.is_whitespace();
            rest = after;
        }
        out
    }

    fn type_of(&self, binding: At) -> Option<String> {
        let tree = &self.source.tree;
        for up in tree.above(binding) {
            if tree.is(up, &[Kind::Parameters, Kind::Function]) {
                return None;
            }
            if let Some(written) = tree.children(up).find(|child| tree.kind(*child) == Kind::Type) {
                return Some(self.source.written(written))
                    .filter(|text| *text != "var")
                    .map(|text| self.resolved(text));
            }
        }
        None
    }

    fn variable(&self, name: &str, block: &Block) -> Option<At> {
        let tree = &self.source.tree;
        let mut below = block.first();
        for up in tree.above(block.first()) {
            let member = tree.kind(up) == Kind::Class;
            let found = self
                .bindings
                .get(&(up, name))
                .filter(|(child, _)| member || *child < below);
            if let Some((_, binding)) = found {
                return Some(*binding);
            }
            below = up;
        }
        None
    }

    fn name(&self, at: At, block: &Block) -> Option<String> {
        let (tree, name) = (&self.source.tree, self.source.written(at));
        if let Some(found) = self.variable(name, block) {
            return self.type_of(found);
        }
        if let Some(full) = self.imports.get(name) {
            return Some((*full).to_string());
        }
        let holder = tree
            .parent(at)
            .is_some_and(|up| tree.is(up, &[Kind::Member, Kind::Other]) && tree.child(up, 0) == Some(at));
        (holder && uppercase(name)).then(|| self.type_name(name))
    }

    fn meaning(&self, block: &Block) -> Option<Vec<String>> {
        let tree = &self.source.tree;
        let parts = || block.statements.iter().flat_map(|statement| tree.within(*statement));
        let inner: BTreeSet<&str> = parts()
            .filter(|at| tree.kind(*at) == Kind::Binding)
            .map(|at| self.source.written(at))
            .collect();
        let mut known: HashMap<&str, String> = HashMap::new();
        let mut found = Vec::new();
        for at in parts() {
            let written = self.source.written(at);
            match tree.kind(at) {
                Kind::Type => found.push(self.resolved(written)),
                Kind::Name if !inner.contains(written) && !known.contains_key(written) => {
                    let name = self.name(at, block)?;
                    found.push(name.clone());
                    known.insert(written, name);
                }
                Kind::Call => {
                    let own = tree.child(at, 0).filter(|called| tree.kind(*called) == Kind::Property);
                    if let Some(called) = own {
                        found.push((*self.imports.get(self.source.written(called))?).to_string());
                    }
                }
                _ => {}
            }
        }
        Some(found)
    }
}

pub fn meaning<'t>(
    path: &str,
    file: &'t SourceFile,
    source: &Source<'t>,
    blocks: &[Block],
) -> Vec<Option<Vec<String>>> {
    let scope = Scope::of(path, file, source);
    blocks.iter().map(|block| scope.meaning(block)).collect()
}
