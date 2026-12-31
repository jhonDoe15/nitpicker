//! Name resolution inside one file: package, imports, enclosing types, type parameters.
use super::index::TypeIndex;
use super::model::{ClassInfo, OBJECT, Type};
use crate::engine::source::Up;
use crate::engine::source::{SourceFile, children, named_children};
use crate::java::fields::Fields;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use std::cell::{Cell, RefCell};
use tree_sitter::Node;

mod members;

const INCOMPATIBLE: &str = "com.google.errorprone.annotations.IncompatibleModifiers";
const REQUIRED: &str = "com.google.errorprone.annotations.RequiredModifiers";

pub const TYPE_DECLARATIONS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

#[derive(Default)]
pub struct FileScope {
    pub package: String,
    pub single: HashMap<String, String>,
    pub on_demand: Vec<String>,
    pub static_single: HashMap<String, Vec<String>>,
    pub static_on_demand: Vec<String>,
    /// Every class in the file by node id: members, local classes (`Outer.1Local`) and anonymous ones (`Outer.1`).
    pub names: HashMap<usize, String>,
    /// Where each class of `names` is written, so that one is found without walking the file.
    pub spans: HashMap<String, (usize, usize)>,
}

fn name_text<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    children(node)
        .into_iter()
        .find(|child| matches!(child.kind(), "scoped_identifier" | "identifier"))
        .map_or_default(|child| file.text_of(child))
}

impl FileScope {
    pub fn of(file: &SourceFile) -> FileScope {
        let mut scope = FileScope::default();
        for node in children(file.tree.root_node()) {
            match node.kind() {
                "package_declaration" => scope.package = name_text(file, node).to_string(),
                "import_declaration" => {
                    let parts = children(node);
                    let is_static = parts.iter().any(|part| part.kind() == "static");
                    let star = parts.iter().any(|part| part.kind() == "asterisk");
                    let name = name_text(file, node).to_string();
                    let (owner, last) = name.rsplit_once('.').unwrap_or(("", &name));
                    match (is_static, star) {
                        (false, false) => {
                            scope.single.insert(last.to_string(), name.clone());
                        }
                        (false, true) => scope.on_demand.push(name),
                        (true, false) => {
                            scope
                                .static_single
                                .entry(last.to_string())
                                .or_default()
                                .push(owner.to_string());
                        }
                        (true, true) => scope.static_on_demand.push(name),
                    }
                }
                _ => {}
            }
        }
        scope.add_imported_modules(file);
        let package = scope.package.clone();
        crate::java::javac::classes::number(file, &package, &mut scope.names, &mut scope.spans);
        scope
    }

    /// The node under `root`, the tree this scope was read from, that declares the class `name`.
    pub fn declaration_of<'t>(&self, root: Node<'t>, name: &str) -> Option<Node<'t>> {
        let (start, end) = *self.spans.get(name)?;
        let mut node = root.descendant_for_byte_range(start, end)?;
        while self.names.get(&node.id()).is_none_or(|known| known != name) {
            node = node.parent()?;
        }
        Some(node)
    }

    /// The packages of `import module` come after the `*` imports, which shadow them.
    fn add_imported_modules(&mut self, file: &SourceFile) {
        use crate::java::grammar::modules;
        let imports_base = children(file.tree.root_node())
            .into_iter()
            .any(|node| node.kind() == "module_import_declaration" && modules::name(file, node) == "java.base");
        if imports_base {
            self.on_demand
                .extend(modules::JAVA_BASE.iter().map(|package| (*package).to_string()));
        }
    }
}

pub fn declared_name(_file: &SourceFile, scope: &FileScope, declaration: Node) -> Option<String> {
    scope.names.get(&declaration.id()).cloned()
}

/// The class a node belongs to when the walk up from `inner` reaches `node`: anonymous classes only count from inside
/// their body.
pub fn class_at(scope: &FileScope, node: Node, inner: Node) -> Option<String> {
    let counts = inner.kind() == "class_body" || TYPE_DECLARATIONS.contains(&node.kind());
    counts.then(|| scope.names.get(&node.id()).cloned()).flatten()
}

/// Enclosing classes, innermost first.
pub fn enclosing_types(scope: &FileScope, at: Node) -> Vec<String> {
    let mut found = Vec::new();
    let mut inner = at;
    let mut current = Some(at);
    while let Some(node) = current {
        found.extend(class_at(scope, node, inner));
        inner = node;
        current = crate::engine::source::parent(node);
    }
    found
}

pub fn enclosing_type(_file: &SourceFile, scope: &FileScope, at: Node) -> Option<String> {
    enclosing_types(scope, at).into_iter().next()
}

pub fn type_parameter<'t>(file: &SourceFile, at: Node<'t>, name: &str) -> Option<Node<'t>> {
    let named = |parameter: &Node| {
        children(*parameter)
            .into_iter()
            .find(|child| matches!(child.kind(), "type_identifier" | "identifier"))
            .is_some_and(|child| file.text_of(child) == name)
    };
    // Only declarations carry type parameters: the bodies and blocks in between are not searched.
    std::iter::successors(Some(at), |node| crate::engine::source::parent(*node))
        .filter(|node| node.kind().ends_with("_declaration"))
        .filter_map(|node| {
            let own = || {
                children(node)
                    .into_iter()
                    .find(|child| child.kind() == "type_parameters")
            };
            node.field("type_parameters").or_else(own)
        })
        .find_map(|list| {
            children(list)
                .into_iter()
                .find(|child| child.kind() == "type_parameter" && named(child))
        })
}

/// The number of constants an enum declares.
fn constant_count(declaration: Node) -> u32 {
    let body = children(declaration)
        .into_iter()
        .find(|child| child.kind() == "enum_body");
    let members = body.map_or_default(children);
    members.iter().filter(|member| member.kind() == "enum_constant").count() as u32
}

fn unannotated(node: Node) -> Node {
    match node.kind() {
        "annotated_type" => crate::engine::source::named_children(node).pop().unwrap_or(node),
        _ => node,
    }
}

pub struct Resolver<'a> {
    pub index: &'a TypeIndex,
    pub file: &'a SourceFile,
    pub scope: &'a FileScope,
    pub(super) cache: RefCell<HashMap<usize, Option<Type>>>,
    pub(super) depth: Cell<u32>,
    /// Expressions whose context is being worked out, so that work does not ask for them again.
    pub(super) busy: RefCell<HashSet<usize>>,
    /// Counts answers given without a part that was still being worked out; such answers are not kept.
    pub(super) skipped: Cell<u64>,
    /// Types worked out since the outermost question began; past a limit the question is given up.
    pub(super) work: Cell<u32>,
    /// Types worked out since the resolver was made.
    #[cfg(test)]
    pub(super) steps: Cell<u64>,
    /// Calls whose method is being picked right now: asking again from inside would repeat all of that work.
    pub(super) resolving: RefCell<HashMap<usize, u8>>,
    /// Where the call being picked is written, which decides the private members it sees.
    pub(super) site: Cell<Option<usize>>,
    /// Type parameters whose bound is being read, so bounds that go round in a circle end.
    bounding: RefCell<HashSet<usize>>,
    /// Type variables in scope stay themselves instead of standing for their bounds.
    pub(super) symbolic: bool,
    /// An answer worked out while a guard refused part of the work is never cached, so a cached type does not depend on
    /// which question came first. Off for PMD, whose own answers depend on that order and are matched as they are.
    pub(super) exact: bool,
    /// Bounded wildcards keep their kind, for types that are printed.
    bounded: bool,
    /// Members keep their types as declared (`expr/declared.rs`): with bounded wildcards, and type variables in scope.
    pub(super) as_declared: bool,
    /// Whether the variables of a `case` are known in its own guard.
    pub(super) in_guards: bool,
    pub(super) mapping: RefCell<HashMap<usize, u8>>,
    pub(super) solved: std::rc::Rc<RefCell<super::expr::Solved>>,
    pub(super) loose: RefCell<HashMap<usize, Option<Type>>>,
    /// For an exact resolver, the outer guards that refused work since the outermost question began.
    pub(super) refused: RefCell<Vec<super::expr::Guard>>,
    /// For an exact resolver, answers worked out while outer guards refused work, with those guards.
    pub(super) guarded: RefCell<HashMap<usize, Vec<super::expr::Kept>>>,
    /// What each type node stands for, asked many times by the rules.
    written: RefCell<HashMap<(usize, bool), Option<Type>>>,
    simples: RefCell<HashMap<(usize, String), Option<String>>>,
    pub(super) locals: RefCell<HashMap<usize, std::rc::Rc<Vec<(String, usize, u32, u32)>>>>,
    /// The pattern variables declared in a method, lambda or class body: where each starts, its name and its type.
    /// The patterns that bind a name after a statement of a block: where each statement and pattern starts.
    pub(super) bound: RefCell<HashMap<(usize, String), std::rc::Rc<Vec<(usize, usize)>>>>,
    pub(super) patterns: RefCell<HashMap<usize, std::rc::Rc<Vec<(usize, String, Option<Type>)>>>>,
    /// The method each call resolved to when asked from the outside: several rules ask about the same call.
    pub(super) calls: RefCell<HashMap<usize, Option<std::rc::Rc<super::expr::Call>>>>,
    /// The value of each `+` chain asked about, so a chain asked at every level is folded once.
    pub(super) strings: super::folding::Folded<super::folding::Piece>,
    /// The value of each numeric and each boolean operator asked about, for the same reason.
    pub(super) numbers: super::folding::Folded<super::constant::Constant>,
    pub(super) booleans: super::folding::Folded<bool>,
    /// Whether a string literal is added on the left spine of each `+` asked about.
    pub(super) spines: super::folding::Folded<bool>,
}

fn written_names<'f>(file: &'f SourceFile, list: Option<Node>) -> Vec<&'f str> {
    list.map_or_default(children)
        .into_iter()
        .filter(|child| child.kind() == "type_parameter")
        .filter_map(|parameter| {
            children(parameter)
                .into_iter()
                .find(|c| matches!(c.kind(), "type_identifier" | "identifier"))
        })
        .map(|name| file.text_of(name))
        .collect()
}

/// What a resolver has worked out about a file, kept to hand to the next resolver of the same file.
#[derive(Default)]
pub struct Memory {
    cache: HashMap<usize, Option<Type>>,
    loose: HashMap<usize, Option<Type>>,
    written: HashMap<(usize, bool), Option<Type>>,
    simples: HashMap<(usize, String), Option<String>>,
    locals: HashMap<usize, std::rc::Rc<Vec<(String, usize, u32, u32)>>>,
    patterns: HashMap<usize, std::rc::Rc<Vec<(usize, String, Option<Type>)>>>,
    calls: HashMap<usize, Option<std::rc::Rc<super::expr::Call>>>,
    mapping: HashMap<usize, u8>,
}

/// The annotations SpotBugs reads as `@CheckForNull`; others of that simple name mean nothing to it.
pub const CHECK_FOR_NULL_NAMES: &[&str] = &[
    "javax.annotation.CheckForNull",
    "edu.umd.cs.findbugs.annotations.CheckForNull",
];

impl<'a> Resolver<'a> {
    /// A resolver that starts from what an earlier resolver of the same file and tree worked out.
    pub fn remembering(
        index: &'a TypeIndex,
        file: &'a SourceFile,
        scope: &'a FileScope,
        memory: Memory,
    ) -> Resolver<'a> {
        let resolver = Resolver::new(index, file, scope);
        *resolver.cache.borrow_mut() = memory.cache;
        *resolver.loose.borrow_mut() = memory.loose;
        *resolver.written.borrow_mut() = memory.written;
        *resolver.simples.borrow_mut() = memory.simples;
        *resolver.locals.borrow_mut() = memory.locals;
        *resolver.patterns.borrow_mut() = memory.patterns;
        *resolver.calls.borrow_mut() = memory.calls;
        *resolver.mapping.borrow_mut() = memory.mapping;
        resolver
    }

    /// What this resolver worked out, for the next resolver of the same file and tree.
    pub fn memory(self) -> Memory {
        Memory {
            cache: self.cache.into_inner(),
            loose: self.loose.into_inner(),
            written: self.written.into_inner(),
            simples: self.simples.into_inner(),
            locals: self.locals.into_inner(),
            patterns: self.patterns.into_inner(),
            calls: self.calls.into_inner(),
            mapping: self.mapping.into_inner(),
        }
    }

    pub fn new(index: &'a TypeIndex, file: &'a SourceFile, scope: &'a FileScope) -> Resolver<'a> {
        Resolver {
            index,
            file,
            scope,
            cache: RefCell::new(HashMap::default()),
            depth: Cell::new(0),
            busy: RefCell::new(HashSet::default()),
            skipped: Cell::new(0),
            work: Cell::new(0),
            #[cfg(test)]
            steps: Cell::new(0),
            resolving: RefCell::new(HashMap::default()),
            site: Cell::new(None),
            bounding: RefCell::default(),
            symbolic: false,
            exact: false,
            bounded: false,
            in_guards: false,
            as_declared: false,
            loose: RefCell::new(HashMap::default()),
            refused: RefCell::new(Vec::new()),
            guarded: RefCell::new(HashMap::default()),
            written: RefCell::new(HashMap::default()),
            locals: RefCell::new(HashMap::default()),
            mapping: RefCell::new(HashMap::default()),
            solved: Default::default(),
            patterns: RefCell::new(HashMap::default()),
            bound: RefCell::default(),
            calls: RefCell::new(HashMap::default()),
            simples: RefCell::new(HashMap::default()),
            strings: RefCell::new(HashMap::default()),
            numbers: RefCell::new(HashMap::default()),
            booleans: RefCell::new(HashMap::default()),
            spines: RefCell::new(HashMap::default()),
        }
    }

    /// Where the lookup of a simple name starts to matter: every node below the same place sees the same classes.
    fn lookup_place(at: Node) -> usize {
        let mut inner = at;
        let mut current = Some(at);
        while let Some(node) = current {
            let holds = matches!(
                node.kind(),
                "block" | "constructor_body" | "switch_block_statement_group" | "program"
            );
            let around = crate::engine::source::parent(node);
            let member = around.is_some_and(|owner| {
                TYPE_DECLARATIONS.contains(&owner.kind())
                    && (owner.field("body") == Some(node)
                        || (owner.kind() == "record_declaration" && owner.field("parameters") == Some(node)))
            });
            if (holds || member || node.kind() == "class_body") && node.id() != at.id() {
                return node.id();
            }
            inner = node;
            current = around;
        }
        inner.id()
    }

    /// A resolver whose cached types do not depend on the order of the questions, as javac's do.
    pub fn exact(index: &'a TypeIndex, file: &'a SourceFile, scope: &'a FileScope) -> Resolver<'a> {
        Resolver {
            exact: true,
            ..Resolver::new(index, file, scope)
        }
    }

    /// A resolver that knows the variables of a `case` in the guard of that `case`, as javac does. The others follow PMD,
    /// which does not.
    pub fn guarding(index: &'a TypeIndex, file: &'a SourceFile, scope: &'a FileScope) -> Resolver<'a> {
        Resolver {
            in_guards: true,
            ..Resolver::new(index, file, scope)
        }
    }

    /// A second resolver for the same file whose types keep the type variables in scope, as javac prints them.
    pub fn symbolic(&self) -> Resolver<'a> {
        Resolver {
            symbolic: true,
            in_guards: self.in_guards,
            ..Resolver::new(self.index, self.file, self.scope)
        }
    }

    pub fn printing(&self) -> Resolver<'a> {
        Resolver {
            bounded: true,
            ..self.symbolic()
        }
    }

    /// A `printing` resolver that also reads the types of members as they are declared, as javac's lint needs them.
    pub fn linting(&self) -> Resolver<'a> {
        Resolver {
            as_declared: true,
            in_guards: true,
            ..self.printing()
        }
    }

    /// A second resolver for the same file whose types keep bounded wildcards.
    pub fn wildcards(&self) -> Resolver<'a> {
        Resolver {
            bounded: true,
            ..Resolver::new(self.index, self.file, self.scope)
        }
    }

    /// The class a simple name stands for at a place. Every place directly inside the same block or class body
    /// gets the same answer, so it is kept per block or body.
    fn simple(&self, at: Node, name: &str) -> Option<String> {
        let key = (Self::lookup_place(at), name.to_string());
        if let Some(known) = self.simples.borrow().get(&key) {
            return known.clone();
        }
        let found = self.read_simple(at, name);
        self.simples.borrow_mut().insert(key, found.clone());
        found
    }

    fn read_simple(&self, at: Node, name: &str) -> Option<String> {
        let mut inner = at;
        let mut current = Some(at);
        while let Some(node) = current {
            let found = self
                .local_class(node, name)
                .or_else(|| self.visible_member(node, inner, name));
            if found.is_some() {
                return found;
            }
            inner = node;
            current = crate::engine::source::parent(node);
        }
        self.imported(name)
    }

    /// The class of that name that a block declares.
    fn local_class(&self, node: Node, name: &str) -> Option<String> {
        if !matches!(
            node.kind(),
            "block" | "constructor_body" | "switch_block_statement_group"
        ) {
            return None;
        }
        let local = children(node)
            .into_iter()
            .find(|child| TYPE_DECLARATIONS.contains(&child.kind()) && self.is_named(*child, name));
        self.scope.names.get(&local?.id()).cloned()
    }

    pub(super) fn is_named(&self, declaration: Node, name: &str) -> bool {
        declaration
            .field("name")
            .is_some_and(|written| self.file.text_of(written) == name)
    }

    /// The member class of that name, or the class itself, that a class shows to its part `inner`.
    fn visible_member(&self, node: Node, inner: Node, name: &str) -> Option<String> {
        // Names in the header of a class are looked up around it: its members and what it inherits are not in scope
        // there. The components of a record are the exception: they see the members.
        let inside = |field: &'static str| node.field(field) == Some(inner);
        let declares = TYPE_DECLARATIONS.contains(&node.kind());
        if declares && !inside("body") && !(node.kind() == "record_declaration" && inside("parameters")) {
            return None;
        }
        let owner = class_at(self.scope, node, inner)?;
        for ancestor in self.index.lineage(&owner).iter() {
            let nested = format!("{ancestor}.{name}");
            if self.index.has(&nested) && !self.not_inherited(ancestor, &owner, &nested) {
                return Some(nested);
            }
        }
        (declares && self.is_named(node, name)).then_some(owner)
    }

    /// The class a simple name stands for outside every class of the file: imported, of the package or of `java.lang`.
    fn imported(&self, name: &str) -> Option<String> {
        if let Some(imported) = self.scope.single.get(name) {
            return Some(imported.clone());
        }
        // A single static import of a member type shadows the package's own types, like a single type import.
        // The type can be one the named class inherits.
        let nested = self
            .scope
            .static_single
            .get(name)
            .into_iter()
            .flatten()
            .map(|owner| self.member_class(owner.clone(), &[name]));
        if let Some(found) = nested.into_iter().find(|candidate| self.index.has(candidate)) {
            return Some(found);
        }
        let local = if self.scope.package.is_empty() {
            name.to_string()
        } else {
            format!("{}.{name}", self.scope.package)
        };
        if self.index.has(&local) {
            return Some(local);
        }
        let hidden = match self.on_demand(name) {
            Ok(found) => return Some(found),
            Err(hidden) => hidden,
        };
        let lang = format!("java.lang.{name}");
        // Code that names a class it cannot see does not compile; the class is still the best guess.
        if self.index.has(&lang) { Some(lang) } else { hidden }
    }

    /// The class an import with `*` gives the name, or else one that code here cannot see.
    fn on_demand(&self, name: &str) -> Result<String, Option<String>> {
        let packages = self.scope.on_demand.iter();
        let named = packages.map(|package| (package, format!("{package}.{name}")));
        let mut hidden = None;
        for (package, candidate) in named.filter(|(_, candidate)| self.index.has(candidate)) {
            if self.importable(package, &candidate) {
                return Ok(candidate);
            }
            hidden.get_or_insert(candidate);
        }
        let mut wide = self
            .scope
            .static_on_demand
            .iter()
            .map(|owner| self.member_class(owner.clone(), &[name]));
        wide.find(|candidate| self.index.has(candidate)).ok_or(hidden)
    }

    /// Whether an on-demand import of a package brings in one of its top-level classes: javac and PMD skip a class
    /// that is not public when the file is in another package.
    fn importable(&self, package: &str, class: &str) -> bool {
        use super::model::flag;
        self.index.get(class).is_none_or(|info| {
            info.package != package || info.flags & flag::PUBLIC != 0 || info.package == self.scope.package
        })
    }

    /// A possibly qualified class name as written, without type arguments.
    pub fn class_name(&self, at: Node, text: &str) -> Option<String> {
        let segments: Vec<&str> = text.split('.').map(str::trim).collect();
        if let Some(first) = self.simple(at, segments[0]) {
            return Some(self.member_class(first, &segments[1..]));
        }
        let joined = segments.join(".");
        if self.index.has(&joined) {
            return Some(joined);
        }
        // A package, then a class, then member classes: a member class can be one a supertype declares.
        let outer = (2..segments.len()).find(|end| self.index.has(&segments[..*end].join(".")));
        if let Some(end) = outer {
            return Some(self.member_class(segments[..end].join("."), &segments[end..]));
        }
        (segments.len() > 1 && segments[0].chars().all(char::is_lowercase)).then_some(joined)
    }

    /// The member class a path of names leads to from a class; each step also looks in the supertypes.
    fn member_class(&self, mut name: String, path: &[&str]) -> String {
        for segment in path {
            let nested = self
                .index
                .lineage(&name)
                .iter()
                .map(|ancestor| (ancestor, format!("{ancestor}.{segment}")))
                .find(|(ancestor, candidate)| {
                    self.index.has(candidate) && !self.not_inherited(ancestor, &name, candidate)
                })
                .map(|(_, candidate)| candidate);
            name = nested.unwrap_or(format!("{name}.{segment}"));
        }
        name
    }

    /// Whether the member class `nested` of a supertype `ancestor` of `owner` is left out of what `owner` inherits: a
    /// private one, or a package-private one of another package than this file's. `java.util.LinkedHashMap.Entry` is
    /// such a class, so `Entry` in a `LinkedHashMap` subclass elsewhere is `java.util.Map.Entry`. Members of an
    /// interface are public even when the source does not say so.
    fn not_inherited(&self, ancestor: &str, owner: &str, nested: &str) -> bool {
        use super::model::flag;
        let Some(info) = self.index.get(nested).filter(|_| ancestor != owner) else {
            return false;
        };
        let open = info.flags & (flag::PUBLIC | flag::PROTECTED) != 0
            || self.index.get(ancestor).is_some_and(|outer| outer.is_interface);
        info.flags & flag::PRIVATE != 0 || (!open && info.package != self.scope.package)
    }

    /// The bound of a type parameter. Several bounds become one class type named `A&B`.
    pub fn bound(&self, parameter: Node) -> Type {
        if !self.bounding.borrow_mut().insert(parameter.id()) {
            return Type::class(OBJECT);
        }
        let found = self.read_bound(parameter);
        self.bounding.borrow_mut().remove(&parameter.id());
        found
    }

    fn read_bound(&self, parameter: Node) -> Type {
        let list = children(parameter)
            .into_iter()
            .find(|child| child.kind() == "type_bound");
        let written: Vec<Node> = list
            .map_or_default(crate::engine::source::named_children)
            .into_iter()
            .map(unannotated)
            .collect();
        // A lone bound with type arguments keeps one wildcard each, so that it does not read as a raw type.
        if let [only] = written.as_slice() {
            let given = only
                .child_by_field_name("type_arguments")
                .or_else(|| only.named_child(1))
                .filter(|_| only.kind() == "generic_type");
            let count = given.map_or(0, |given| crate::engine::source::named_children(given).len());
            if let Some(Type::Class(name, _)) = only
                .named_child(0)
                .filter(|_| count > 0)
                .and_then(|named| self.written(named, false))
            {
                return Type::Class(name, vec![Type::Wildcard; count]);
            }
        }
        let parts: Vec<String> = written
            .into_iter()
            .map(|part| {
                if part.kind() == "generic_type" {
                    part.named_child(0).unwrap_or(part)
                } else {
                    part
                }
            })
            .filter_map(|part| self.written(part, false))
            .map(|kind| kind.name())
            .collect();
        if parts.is_empty() {
            Type::class(OBJECT)
        } else {
            Type::class(&parts.join("&"))
        }
    }

    /// The type a type node stands for. Type variables stay variables for member signatures
    /// (`keep`), and become their bound where an expression of that type is used.
    pub fn written(&self, node: Node, keep: bool) -> Option<Type> {
        let keep = keep || self.symbolic;
        let key = (node.id(), keep);
        if let Some(known) = self.written.borrow().get(&key) {
            return known.clone();
        }
        let kind = self.read_written(node, keep);
        self.written.borrow_mut().insert(key, kind.clone());
        kind
    }

    fn read_written(&self, node: Node, keep: bool) -> Option<Type> {
        match node.kind() {
            "integral_type" | "floating_point_type" | "boolean_type" | "void_type" => {
                let name = [
                    "byte", "short", "int", "long", "char", "float", "double", "boolean", "void",
                ]
                .into_iter()
                .find(|name| *name == self.file.text_of(node))?;
                Some(Type::Primitive(name))
            }
            "array_type" => {
                let mut kind = self.written(node.field("element")?, keep)?;
                let dimensions = node.field("dimensions")?;
                for _ in 0..self.file.text_of(dimensions).matches('[').count() {
                    kind = Type::Array(Box::new(kind));
                }
                Some(kind)
            }
            "generic_type" => self.generic(node, keep),
            "wildcard" => {
                let bound = crate::engine::source::named_children(node)
                    .into_iter()
                    .rev()
                    .find_map(|part| self.written(part, keep));
                let lower = children(node).into_iter().any(|part| part.kind() == "super");
                Some(match bound {
                    Some(bound) if self.bounded => Type::Bounded(lower, Box::new(bound)),
                    other => other.unwrap_or(Type::Wildcard),
                })
            }
            "annotated_type" => self.written(crate::engine::source::named_children(node).pop()?, keep),
            "type_identifier" | "scoped_type_identifier" | "identifier" | "scoped_identifier" => self.named(node, keep),
            _ => None,
        }
    }

    fn generic(&self, node: Node, keep: bool) -> Option<Type> {
        let Type::Class(name, _) = self.written(node.named_child(0)?, keep)? else {
            return None;
        };
        let list = children(node)
            .into_iter()
            .find(|child| child.kind() == "type_arguments");
        let arguments = list
            .map_or_default(crate::engine::source::named_children)
            .into_iter()
            .filter(|argument| !argument.kind().ends_with("comment"))
            .map(|argument| self.written(argument, keep).unwrap_or(Type::class("?")))
            .collect();
        Some(Type::Class(name, arguments))
    }

    /// The class or type variable a name stands for, annotations and type arguments left out.
    fn named(&self, node: Node, keep: bool) -> Option<Type> {
        let mut segments = Vec::new();
        if node.child_count() == 0 {
            segments.push(self.file.text_of(node));
        }
        crate::engine::source::walk(node, |part| {
            if node.child_count() == 0 {
                return;
            }
            let annotation =
                crate::engine::source::ancestor(part, &["marker_annotation", "annotation", "type_arguments"]);
            let inside = annotation
                .is_some_and(|found| found.start_byte() >= node.start_byte() && found.end_byte() <= node.end_byte());
            if matches!(part.kind(), "identifier" | "type_identifier") && part.child_count() == 0 && !inside {
                segments.push(self.file.text_of(part));
            }
        });
        let text = segments.join(".");
        if !text.contains('.')
            && let Some(parameter) = type_parameter(self.file, node, &text)
        {
            return Some(if keep {
                Type::Variable(text)
            } else {
                self.bound(parameter)
            });
        }
        self.class_name(node, &text).map(|name| Type::Class(name, Vec::new()))
    }

    pub fn type_node(&self, node: Node) -> Option<Type> {
        self.written(node, false)
    }

    /// A written type with the type variables in it kept.
    pub fn generic_type_node(&self, node: Node) -> Option<Type> {
        self.written(node, true)
    }

    fn with_dimensions(&self, holder: Node, mut kind: Type) -> Type {
        if let Some(dimensions) = holder.field("dimensions") {
            for _ in 0..self.file.text_of(dimensions).matches('[').count() {
                kind = Type::Array(Box::new(kind));
            }
        }
        kind
    }

    fn declared(&self, declaration: Node, declarator: Option<Node>, keep: bool) -> Option<Type> {
        let kind = self.written(declaration.field("type")?, keep)?;
        Some(self.with_dimensions(declarator.unwrap_or(declaration), kind))
    }

    pub fn declared_type(&self, declaration: Node, declarator: Option<Node>) -> Option<Type> {
        self.declared(declaration, declarator, false)
    }

    /// A declared type with the type variables in it kept.
    pub fn generic_declared_type(&self, declaration: Node, declarator: Option<Node>) -> Option<Type> {
        self.declared(declaration, declarator, true)
    }

    /// Erased and generic parameter types, and whether the last one is variable arity.
    fn parameter_names(&self, member: Node) -> Vec<String> {
        let mut names = Vec::new();
        for parameter in member.child_by_field_name("parameters").map_or_default(children) {
            let holder = match parameter.kind() {
                "formal_parameter" => parameter,
                "spread_parameter" => match children(parameter)
                    .into_iter()
                    .find(|part| part.kind() == "variable_declarator")
                {
                    Some(declarator) => declarator,
                    None => continue,
                },
                _ => continue,
            };
            names.push(
                holder
                    .child_by_field_name("name")
                    .map_or_default(|name| self.file.text_of(name).to_string()),
            );
        }
        names
    }

    /// The types a `throws` clause lists; one that cannot be read is kept as `?`.
    fn thrown(&self, member: Node) -> Vec<Type> {
        let Some(clause) = children(member).into_iter().find(|part| part.kind() == "throws") else {
            return Vec::new();
        };
        let mut cursor = clause.walk();
        clause
            .named_children(&mut cursor)
            .map(|kind| self.written(kind, true).unwrap_or(Type::class("?")))
            .collect()
    }

    pub fn parameters(&self, list: Option<Node>) -> (Vec<Type>, Vec<Type>, bool) {
        let mut erased = Vec::new();
        let mut generic = Vec::new();
        let mut varargs = false;
        for parameter in list.map_or_default(children) {
            let unknown = Type::class("?");
            let both = |keep: bool| match parameter.kind() {
                "formal_parameter" => Some(self.declared(parameter, None, keep).unwrap_or(unknown.clone())),
                "spread_parameter" => {
                    let mut cursor = parameter.walk();
                    let element = parameter
                        .named_children(&mut cursor)
                        .find_map(|child| self.written(child, keep));
                    Some(Type::Array(Box::new(element.unwrap_or(unknown.clone()))))
                }
                _ => None,
            };
            let Some(kind) = both(false) else { continue };
            varargs |= parameter.kind() == "spread_parameter" || self.file.text_of(parameter).contains("...");
            erased.push(kind.erased());
            generic.push(both(true).unwrap_or(unknown));
        }
        (erased, generic, varargs)
    }

    /// A written type the way javac prints it: qualified names, type arguments, no spaces after commas.
    fn shown_type(&self, node: Node, nested: bool) -> String {
        fn named(node: Node) -> Vec<Node> {
            crate::engine::source::named_children(node)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment") && !part.kind().ends_with("annotation"))
                .collect()
        }
        match node.kind() {
            "array_type" => {
                let element = node
                    .child_by_field_name("element")
                    .map_or_default(|element| self.shown_type(element, nested));
                let count = node
                    .child_by_field_name("dimensions")
                    .map_or(1, |dimensions| self.file.text_of(dimensions).matches('[').count());
                format!("{element}{}", "[]".repeat(count))
            }
            "generic_type" => {
                let parts = named(node);
                let base = parts.first().map_or_default(|base| self.shown_type(*base, nested));
                let given = parts
                    .iter()
                    .find(|part| part.kind() == "type_arguments")
                    .map_or_default(|list| named(*list));
                format!(
                    "{base}<{}>",
                    given
                        .into_iter()
                        .map(|one| self.shown_type(one, true))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }
            "wildcard" => {
                let bound = named(node).into_iter().last().map(|bound| self.shown_type(bound, true));
                let word = if children(node).iter().any(|part| part.kind() == "super") {
                    "super"
                } else {
                    "extends"
                };
                bound.map_or("?".to_string(), |bound| format!("? {word} {bound}"))
            }
            "annotated_type" => {
                let inner = named(node)
                    .into_iter()
                    .last()
                    .map_or_default(|inner| self.shown_type(inner, nested));
                let marks = crate::engine::source::named_children(node)
                    .into_iter()
                    .filter(|part| nested && part.kind().ends_with("annotation"));
                let names = marks.filter_map(|mark| mark.child_by_field_name("name")).map(|name| {
                    self.written(name, true)
                        .map_or_else(|| self.file.text_of(name).to_string(), |kind| kind.name())
                });
                names.map(|name| format!("@{name} ")).collect::<String>() + &inner
            }
            "type_identifier" | "scoped_type_identifier" => self
                .written(node, true)
                .map_or_else(|| self.file.text_of(node).to_string(), |kind| kind.name()),
            _ => self.file.text_of(node).to_string(),
        }
    }

    fn shown_parameters(&self, member: Node) -> String {
        let list = member.child_by_field_name("parameters").map_or_default(children);
        let listed = list
            .into_iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"));
        let one = |part: Node| {
            let written = part.child_by_field_name("type").or_else(|| {
                crate::engine::source::named_children(part)
                    .into_iter()
                    .find(|child| child.kind().ends_with("type") || child.kind().ends_with("identifier"))
            });
            let shown = written.map_or_default(|written| self.shown_type(written, false));
            if part.kind() == "spread_parameter" {
                format!("{shown}...")
            } else {
                shown
            }
        };
        listed.map(one).collect::<Vec<_>>().join(",")
    }

    /// Whether a parameter is written with an annotation inside its type, not before it.
    fn annotated_type(&self, parameter: Node) -> bool {
        let outside = |part: &Node| part.kind() != "modifiers";
        children(parameter)
            .iter()
            .filter(|part| outside(part))
            .any(|part| self.file.text_of(*part).contains('@'))
    }

    /// Whether a method carries an annotation that makes it an initializer.
    fn starts(&self, member: Node) -> bool {
        crate::java::helpers::annotation_names(self.file, member)
            .into_iter()
            .any(|written| {
                written.rsplit('.').next() == Some("Initializer")
                    || self
                        .class_name(member, written)
                        .is_some_and(|name| super::model::STARTERS.contains(&name.as_str()))
            })
    }

    /// The text given to an annotation named `Contract`, when it is written as one string.
    fn contract(&self, member: Node) -> String {
        let modifiers = children(member).into_iter().find(|part| part.kind() == "modifiers");
        let marks = modifiers
            .map_or_default(children)
            .into_iter()
            .filter(|part| part.kind() == "annotation");
        let named = |mark: &Node| {
            mark.child_by_field_name("name")
                .is_some_and(|name| self.file.text_of(name).rsplit('.').next() == Some("Contract"))
        };
        let Some(given) = marks
            .into_iter()
            .find(named)
            .and_then(|mark| mark.child_by_field_name("arguments"))
        else {
            return String::new();
        };
        let mut text = None;
        for part in crate::engine::source::named_children(given) {
            let value = match part.kind() {
                "element_value_pair"
                    if part
                        .child_by_field_name("key")
                        .is_some_and(|key| self.file.text_of(key) == "value") =>
                {
                    part.child_by_field_name("value")
                }
                "string_literal" => Some(part),
                _ => None,
            };
            text = text.or(value.and_then(|value| super::expr::literal_text(self.file, value)));
        }
        text.unwrap_or_default()
    }

    /// `NULLABLE_VARARGS` when the array of the variable arity parameter may be null.
    fn open_varargs(&self, member: Node) -> u32 {
        let last = member
            .child_by_field_name("parameters")
            .map_or_default(children)
            .into_iter()
            .rfind(|part| part.is_named() && !part.kind().ends_with("comment"));
        if last.is_some_and(|last| super::super::helpers::spread_marked_nullable(self.file, last)) {
            super::model::flag::NULLABLE_VARARGS
        } else {
            0
        }
    }

    fn nullable_parameters(&self, member: Node) -> u64 {
        let list = member.child_by_field_name("parameters").map_or_default(children);
        let listed = list
            .into_iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"));
        let marked = |part: Node| {
            let spread = part.kind() == "spread_parameter" || self.file.text_of(part).contains("...");
            let names = super::super::helpers::annotation_names(self.file, part);
            if spread {
                names.iter().any(|name| name.ends_with("Nullable"))
            } else {
                super::super::helpers::marked_nullable(self.file, part)
            }
        };
        listed
            .enumerate()
            .filter(|(position, part)| *position < 64 && marked(*part))
            .fold(0, |bits, (position, _)| bits | 1 << position)
    }

    /// The value of string literals joined by `+`.
    fn joined(&self, value: Node) -> Option<String> {
        let value = super::expr::unwrap(value);
        if value.kind() == "binary_expression" && self.file.text_of(value.child_by_field_name("operator")?) == "+" {
            let left = self.joined(value.child_by_field_name("left")?)?;
            return Some(left + &self.joined(value.child_by_field_name("right")?)?);
        }
        super::expr::literal_text(self.file, value)
    }

    /// Full names of the annotations of a declaration, as javac resolves them; a name that is not found stays as
    /// written.
    pub fn annotation_names(&self, declaration: Node) -> Vec<String> {
        let holder = super::super::helpers::modifiers(declaration);
        let annotations = holder
            .map_or_default(children)
            .into_iter()
            .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"));
        let names = annotations
            .filter_map(|annotation| annotation.child_by_field_name("name"))
            .map(|name| self.file.text_of(name));
        names
            .map(|written| {
                self.class_name(declaration, written)
                    .unwrap_or_else(|| written.to_string())
            })
            .collect()
    }

    /// Modifiers and annotations of a method or constructor, the way a class file would hold them.
    fn detail(&self, member: Node, interface: bool) -> super::model::Detail {
        let has = super::super::helpers::has_modifier;
        let mut access = 0u16;
        for (word, bit) in [
            ("public", 1),
            ("private", 2),
            ("protected", 4),
            ("static", 8),
            ("final", 0x10),
            ("synchronized", 0x20),
            ("native", 0x100),
            ("abstract", 0x400),
            ("strictfp", 0x800),
        ] {
            if has(member, word) {
                access |= bit;
            }
        }
        if interface && access & 2 == 0 {
            access |= 1;
            if member.child_by_field_name("body").is_none() && access & 8 == 0 {
                access |= 0x400;
            }
        }
        let parameters = member.child_by_field_name("parameters").map_or_default(children);
        let formal: Vec<Node> = parameters
            .into_iter()
            .filter(|parameter| matches!(parameter.kind(), "formal_parameter" | "spread_parameter"))
            .collect();
        let parameter_annotations = formal
            .iter()
            .map(|parameter| {
                let mut names = self.annotation_names(*parameter);
                if self.nonnull_maybe(*parameter) {
                    names.push(super::model::NONNULL_MAYBE.to_string());
                }
                names
            })
            .collect();
        let parameter_kept = formal
            .iter()
            .map(|parameter| self.kept_annotations(*parameter))
            .collect();
        let mut annotations = self.annotation_names(member);
        annotations.extend(super::deprecation::marks(self.file, member));
        if self.nonnull_maybe(member) {
            annotations.push(super::model::NONNULL_MAYBE.to_string());
        }
        super::model::Detail {
            linked_bounds: self.linked_bounds(member),
            access,
            annotations,
            parameter_annotations,
            guards: self.guard_exprs(member),
            marked: String::new(),
            nullable_types: Vec::new(),
            kept: self.kept_annotations(member),
            parameter_kept,
            result_marks: Vec::new(),
            immutable_type_parameters: Self::marks_type_parameter(
                member,
                |name| self.file.text_of(name),
                "ImmutableTypeParameter",
            ),
            nullness_marks: false,
            parameter_marks: formal.iter().any(|parameter| self.annotated_type(*parameter)),
            generated: false,
            halts: false,
        }
    }

    /// The positions of the type parameters of the declaration that carry an annotation with that simple name.
    fn marks_type_parameter<'t>(member: Node<'t>, text: impl Fn(Node<'t>) -> &'t str, simple: &str) -> Vec<u8> {
        let parameters = children(member)
            .into_iter()
            .filter(|child| child.kind() == "type_parameters")
            .flat_map(children)
            .filter(|part| part.kind() == "type_parameter");
        let marked = |parameter: Node<'t>| {
            children(parameter)
                .into_iter()
                .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
                .filter_map(|annotation| annotation.child_by_field_name("name"))
                .any(|name| text(name).rsplit('.').next() == Some(simple))
        };
        parameters
            .enumerate()
            .filter(|(_, parameter)| marked(*parameter))
            .map(|(at, _)| at as u8)
            .collect()
    }

    /// Whether a declaration carries JSR-305 `@Nonnull(when = When.MAYBE | UNKNOWN | NEVER)`: SpotBugs reads these as
    /// "may be null on purpose", unlike the default `ALWAYS`.
    fn nonnull_maybe(&self, member: Node) -> bool {
        let holder = super::super::helpers::modifiers(member);
        let written = holder
            .map_or_default(children)
            .into_iter()
            .filter(|part| part.kind() == "annotation");
        written
            .filter(|annotation| {
                let name = annotation
                    .child_by_field_name("name")
                    .map(|name| self.file.text_of(name));
                name.and_then(|name| self.class_name(member, name)).as_deref() == Some("javax.annotation.Nonnull")
            })
            .any(|annotation| {
                let pairs = annotation.child_by_field_name("arguments").map_or_default(children);
                pairs
                    .into_iter()
                    .filter(|pair| pair.kind() == "element_value_pair")
                    .any(|pair| {
                        let key = pair.child_by_field_name("key").map(|key| self.file.text_of(key));
                        let value = pair.child_by_field_name("value").map(|value| self.file.text_of(value));
                        key == Some("when")
                            && value.is_some_and(|value| {
                                matches!(value.rsplit('.').next(), Some("MAYBE" | "UNKNOWN" | "NEVER"))
                            })
                    })
            })
    }

    /// Whether a declaration carries `@CheckForNull` (JSR-305 or SpotBugs) or an annotation that is itself annotated with it
    /// (a nickname on a class SpotBugs cannot load is no nickname).
    pub fn check_for_null(&self, member: Node) -> bool {
        super::super::helpers::annotation_names(self.file, member)
            .iter()
            .filter(|name| name.contains("Null"))
            .any(|name| {
                let full = self.class_name(member, name);
                full.as_deref().is_some_and(|full| CHECK_FOR_NULL_NAMES.contains(&full))
                    || full
                        .and_then(|class| self.index.get_seen(&class))
                        .is_some_and(|class| class.flags & super::model::flag::CHECK_FOR_NULL != 0)
            })
    }

    pub fn marks(&self, declaration: Node) -> u32 {
        let holder = super::super::helpers::modifiers(declaration).unwrap_or(declaration);
        let annotations = children(holder)
            .into_iter()
            .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"));
        let names = annotations
            .filter_map(|annotation| annotation.child_by_field_name("name"))
            .map(|name| self.file.text_of(name));
        names.fold(0, |bits, written| {
            let full = self
                .class_name(declaration, written)
                .unwrap_or_else(|| written.to_string());
            bits | super::model::flag::of_annotation(&full)
        })
    }

    /// The bits of the `@Retention` of an annotation type.
    fn retention(&self, declaration: Node) -> u32 {
        if declaration.kind() != "annotation_type_declaration" {
            return 0;
        }
        let Some(holder) = super::super::helpers::modifiers(declaration) else {
            return 0;
        };
        let mut bits = 0;
        for annotation in children(holder).into_iter().filter(|part| part.kind() == "annotation") {
            let Some(name) = annotation.child_by_field_name("name") else {
                continue;
            };
            if self.class_name(declaration, self.file.text_of(name)).as_deref()
                != Some("java.lang.annotation.Retention")
            {
                continue;
            }
            let Some(arguments) = annotation.child_by_field_name("arguments") else {
                continue;
            };
            let mut last = None;
            crate::engine::source::walk(arguments, |part| {
                if part.kind() == "identifier" {
                    last = Some(part);
                }
            });
            bits |= last.map_or(0, |constant| {
                super::model::flag::of_retention(self.file.text_of(constant))
            });
        }
        bits
    }

    fn class_flags(&self, declaration: Node) -> u32 {
        use super::model::flag;
        let has = super::super::helpers::has_modifier;
        let mut bits = self.marks(declaration) | self.retention(declaration);
        let written = super::super::helpers::annotation_names(self.file, declaration);
        if written
            .iter()
            .any(|name| matches!(*name, "Deprecated" | "java.lang.Deprecated"))
        {
            bits |= flag::DEPRECATED;
        }
        if written.iter().any(|name| {
            self.class_name(declaration, name)
                .is_some_and(|full| CHECK_FOR_NULL_NAMES.contains(&full.as_str()))
        }) {
            bits |= flag::CHECK_FOR_NULL;
        }
        for (word, bit) in [
            ("final", flag::FINAL),
            ("public", flag::PUBLIC),
            ("protected", flag::PROTECTED),
            ("static", flag::STATIC),
            ("abstract", flag::ABSTRACT),
            ("sealed", flag::SEALED),
            ("private", flag::PRIVATE),
        ] {
            if has(declaration, word) {
                bits |= bit;
            }
        }
        bits | match declaration.kind() {
            "enum_declaration" => flag::ENUM,
            "record_declaration" => flag::RECORD | flag::FINAL,
            "annotation_type_declaration" => flag::ANNOTATION,
            _ => 0,
        }
    }

    /// Supertypes and type parameters; members are filled in by `members` once every source class is registered.
    pub fn class_header(&self, declaration: Node, name: String) -> ClassInfo {
        let kind = declaration.kind();
        let own = Type::class(&name);
        let own_name = name.clone();
        if matches!(kind, "object_creation_expression" | "enum_constant") {
            return self.anonymous_header(declaration, name);
        }
        let parent = match kind {
            "enum_declaration" => Some(Type::Class("java.lang.Enum".to_string(), vec![own])),
            "record_declaration" => Some(Type::class("java.lang.Record")),
            "class_declaration" => self.listed(declaration, "superclass").into_iter().next(),
            _ => None,
        };
        let mut above = self.listed(declaration, "interfaces");
        above.extend(self.listed(declaration, "extends_interfaces"));
        if kind == "annotation_type_declaration" {
            above.push(Type::class("java.lang.annotation.Annotation"));
        }
        let (container_of, immutable_parameters) = self.immutable_marks(declaration);
        let (mut class_annotations, do_not_mock) = self.class_marks(declaration);
        class_annotations.extend(super::deprecation::marks(self.file, declaration));
        ClassInfo {
            name,
            superclass: parent.as_ref().map(Type::name),
            interfaces: above.iter().map(Type::name).collect(),
            bounded_supers: self.bounded_supers(declaration),
            generic_supers: parent.into_iter().chain(above).collect(),
            package: self.scope.package.clone(),
            type_parameters: self.declared_parameters(declaration),
            source_bounds: self.source_bounds(declaration),
            is_interface: matches!(kind, "interface_declaration" | "annotation_type_declaration"),
            enum_constants: (kind == "enum_declaration").then(|| constant_count(declaration)),
            permitted: self.permitted(declaration, &own_name, &self.listed(declaration, "permits")),
            record_components: (kind == "record_declaration").then(Vec::new),
            targets: self.targets(declaration),
            flags: self.class_flags(declaration) | super::model::flag::SOURCE,
            container_of,
            immutable_parameters,
            incompatible: self.both_modifiers(declaration, INCOMPATIBLE),
            required: self.both_modifiers(declaration, REQUIRED),
            class_annotations,
            do_not_mock,
            ..ClassInfo::default()
        }
    }

    /// The header of an anonymous class: the body of a `new` or of an enum constant.
    fn anonymous_header(&self, declaration: Node, name: String) -> ClassInfo {
        let base = match declaration.kind() {
            "enum_constant" => crate::engine::source::parent(declaration)
                .and_then(|body| crate::engine::source::parent(body))
                .and_then(|owner| self.scope.names.get(&owner.id()))
                .map(|owner| Type::class(owner)),
            _ => self.created(declaration),
        };
        let interface = base
            .as_ref()
            .is_some_and(|base| self.index.get(&base.name()).is_some_and(|info| info.is_interface));
        let named = base.as_ref().map(Type::name);
        ClassInfo {
            name,
            superclass: named.clone().filter(|_| !interface),
            interfaces: named.into_iter().filter(|_| interface).collect(),
            generic_supers: base.into_iter().collect(),
            package: self.scope.package.clone(),
            ..ClassInfo::default()
        }
    }

    /// The type an anonymous class extends. `new Foo<>() {}`: the diamond stands for type arguments, so the parent is
    /// not a raw type. `outer.new Inner() {}` takes `Inner` from the member classes of the type of `outer`, as the
    /// constructor does.
    fn created(&self, creation: Node) -> Option<Type> {
        let written = creation.field("type")?;
        let kind = match self.written_creation(creation) {
            Some(kind @ Type::Class(..)) => kind,
            _ => self.written(written, true)?,
        };
        let diamond = written.kind() == "generic_type" && matches!(&kind, Type::Class(_, given) if given.is_empty());
        Some(if diamond {
            self.index.declared(&kind.name())
        } else {
            kind
        })
    }

    /// The classes a declaration lists: what it extends, implements or permits.
    fn listed(&self, declaration: Node, field: &'static str) -> Vec<Type> {
        let holder = declaration
            .field(field)
            .or_else(|| children(declaration).into_iter().find(|child| child.kind() == field));
        let Some(holder) = holder else { return Vec::new() };
        let list = children(holder)
            .into_iter()
            .find(|child| child.kind() == "type_list")
            .unwrap_or(holder);
        let mut cursor = list.walk();
        list.named_children(&mut cursor)
            .filter_map(|written| self.written(written, true))
            .filter(|kind| matches!(kind, Type::Class(..)))
            .collect()
    }

    /// The type parameters with their bounds.
    fn declared_parameters(&self, declaration: Node) -> Vec<(String, Type)> {
        children(declaration)
            .into_iter()
            .filter(|child| child.kind() == "type_parameters")
            .flat_map(children)
            .filter(|child| child.kind() == "type_parameter")
            .filter_map(|parameter| {
                let named = children(parameter)
                    .into_iter()
                    .find(|c| matches!(c.kind(), "type_identifier" | "identifier"))?;
                Some((self.file.text_of(named).to_string(), self.bound(parameter)))
            })
            .collect()
    }

    fn source_bounds(&self, declaration: Node) -> Vec<Option<String>> {
        children(declaration)
            .into_iter()
            .filter(|child| child.kind() == "type_parameters")
            .flat_map(children)
            .filter(|child| child.kind() == "type_parameter")
            .map(|parameter| {
                let Some(bound) = children(parameter).into_iter().find(|part| part.kind() == "type_bound") else {
                    return Some(OBJECT.to_string());
                };
                let variable = crate::engine::source::named_children(bound)
                    .into_iter()
                    .map(unannotated)
                    .any(|written| type_parameter(self.file, parameter, self.file.text_of(written)).is_some());
                if variable {
                    return None;
                }
                match self.bound(parameter) {
                    Type::Class(name, given) if given.is_empty() && !name.contains('&') => Some(name),
                    _ => None,
                }
            })
            .collect()
    }

    /// What an annotation type lists for both parameters of `@IncompatibleModifiers` or `@RequiredModifiers`.
    fn both_modifiers(&self, declaration: Node, marker: &str) -> Vec<String> {
        if declaration.kind() != "annotation_type_declaration" {
            return Vec::new();
        }
        let of = |key| self.listed_modifiers(declaration, marker, &[key]);
        [of("value"), of("modifier")].concat()
    }

    /// The type parameters a method or constructor declares, with the bound of each.
    fn own_parameters(&self, member: Node) -> (Vec<String>, Vec<Type>) {
        let list = children(member)
            .into_iter()
            .find(|child| child.kind() == "type_parameters");
        let written = list
            .map_or_default(children)
            .into_iter()
            .filter(|child| child.kind() == "type_parameter");
        let bounds = written.map(|parameter| self.bound(parameter)).collect();
        (
            written_names(self.file, list).into_iter().map(String::from).collect(),
            bounds,
        )
    }

    /// The supertypes of a class, interface or record with bounded wildcards kept, when one of them is written with a
    /// wildcard; nothing otherwise, the supertypes then being `generic_supers`.
    fn bounded_supers(&self, declaration: Node) -> Vec<Type> {
        if !matches!(
            declaration.kind(),
            "class_declaration" | "interface_declaration" | "record_declaration"
        ) {
            return Vec::new();
        }
        let holders: Vec<Node> = ["superclass", "interfaces", "extends_interfaces"]
            .into_iter()
            .filter_map(|field| {
                declaration
                    .field(field)
                    .or_else(|| children(declaration).into_iter().find(|child| child.kind() == field))
            })
            .collect();
        if !holders.iter().any(|holder| self.file.text_of(*holder).contains('?')) {
            return Vec::new();
        }
        let wild = self.wildcards();
        let mut found = Vec::new();
        if declaration.kind() == "record_declaration" {
            found.push(Type::class("java.lang.Record"));
        }
        for holder in holders {
            let list = children(holder)
                .into_iter()
                .find(|child| child.kind() == "type_list")
                .unwrap_or(holder);
            found.extend(
                named_children(list)
                    .into_iter()
                    .filter_map(|written| wild.written(written, true))
                    .filter(|kind| matches!(kind, Type::Class(..))),
            );
        }
        found
    }

    /// The constant names that the elements `keys` of the annotation `marker` list on an annotation type, in the order written.
    fn listed_modifiers(&self, declaration: Node, marker: &str, keys: &[&str]) -> Vec<String> {
        let mut found = Vec::new();
        let annotations = super::super::helpers::modifiers(declaration).map_or_default(children);
        for annotation in annotations
            .into_iter()
            .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
        {
            let written = annotation
                .child_by_field_name("name")
                .map_or_default(|name| self.file.text_of(name));
            if self.class_name(declaration, written).as_deref() != Some(marker) {
                continue;
            }
            let Some(list) = annotation.child_by_field_name("arguments") else {
                continue;
            };
            for argument in children(list)
                .into_iter()
                .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
            {
                let (key, value) = match argument.kind() {
                    "element_value_pair" => (
                        argument.child_by_field_name("key").map(|key| self.file.text_of(key)),
                        argument.child_by_field_name("value"),
                    ),
                    _ => (Some("value"), Some(argument)),
                };
                let Some(value) = value.filter(|_| key.is_some_and(|key| keys.contains(&key))) else {
                    continue;
                };
                crate::engine::source::walk(value, |part| {
                    let name = match part.kind() {
                        "identifier" if part.up().is_none_or(|up| up.kind() != "field_access") => Some(part),
                        "field_access" => part.child_by_field_name("field"),
                        _ => None,
                    };
                    found.extend(name.map(|name| self.file.text_of(name).to_string()));
                });
            }
        }
        found
    }

    /// The full names of the annotations on a class declaration, and the reason its `@DoNotMock` gives.
    fn class_marks(&self, declaration: Node) -> (Vec<String>, Option<String>) {
        let holder = super::super::helpers::modifiers(declaration);
        let marks = holder
            .map_or_default(children)
            .into_iter()
            .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"));
        let mut names = Vec::new();
        let mut reason = None;
        for mark in marks {
            let Some(written) = mark.child_by_field_name("name") else {
                continue;
            };
            let text = self.file.text_of(written);
            let full = self.class_name(declaration, text).unwrap_or_else(|| text.to_string());
            if full == "com.google.errorprone.annotations.DoNotMock" {
                let literal = |node: Node| self.file.text_of(node).trim_matches('"').to_string();
                let value = mark.child_by_field_name("arguments").and_then(|list| {
                    children(list).into_iter().find_map(|part| match part.kind() {
                        "string_literal" => Some(literal(part)),
                        "element_value_pair"
                            if part
                                .child_by_field_name("key")
                                .is_some_and(|key| self.file.text_of(key) == "value") =>
                        {
                            part.child_by_field_name("value")
                                .filter(|value| value.kind() == "string_literal")
                                .map(literal)
                        }
                        _ => None,
                    })
                });
                reason = Some(value.unwrap_or_else(|| "Create a real instance instead".to_string()));
            }
            if full == "javax.annotation.meta.TypeQualifierDefault" {
                let listed = mark
                    .child_by_field_name("arguments")
                    .map_or_default(|list| self.file.text_of(list));
                let words: Vec<&str> = listed
                    .split(|character: char| !character.is_alphanumeric() && character != '_')
                    .collect();
                if words.contains(&"PARAMETER") {
                    names.push(super::model::DEFAULT_PARAMETERS.to_string());
                }
                if words.contains(&"METHOD") {
                    names.push(super::model::DEFAULT_RESULTS.to_string());
                }
            }
            names.push(full);
        }
        if self.nonnull_maybe(declaration) {
            names.push(super::model::NONNULL_MAYBE.to_string());
        }
        (names, reason)
    }

    /// The full names of the annotations on a field, and `com.google.inject.Inject#optional` for `@Inject(optional = true)`.
    fn field_annotations(&self, declaration: Node) -> Vec<String> {
        let mut names = self.class_marks(declaration).0;
        names.extend(super::deprecation::marks(self.file, declaration));
        let optional = super::super::helpers::modifiers(declaration)
            .map_or_default(children)
            .into_iter()
            .any(|part| {
                part.kind() == "annotation"
                    && part.child_by_field_name("name").is_some_and(|name| {
                        self.class_name(declaration, self.file.text_of(name)).as_deref()
                            == Some("com.google.inject.Inject")
                    })
                    && part.child_by_field_name("arguments").is_some_and(|list| {
                        children(list).into_iter().any(|pair| {
                            pair.kind() == "element_value_pair"
                                && pair
                                    .child_by_field_name("key")
                                    .is_some_and(|key| self.file.text_of(key) == "optional")
                                && pair
                                    .child_by_field_name("value")
                                    .is_some_and(|value| value.kind() == "true")
                        })
                    })
            });
        if optional {
            names.push("com.google.inject.Inject#optional".to_string());
        }
        names
    }

    /// `@org.mockito.Mock` on the declaration, with no explicit `answer`.
    fn plain_mock(&self, declaration: Node) -> bool {
        let marks = super::super::helpers::modifiers(declaration).map_or_default(children);
        marks.into_iter().any(|part| {
            matches!(part.kind(), "marker_annotation" | "annotation")
                && part.child_by_field_name("name").is_some_and(|name| {
                    self.class_name(declaration, self.file.text_of(name)).as_deref() == Some("org.mockito.Mock")
                })
                && !part.child_by_field_name("arguments").is_some_and(|list| {
                    children(list).into_iter().any(|pair| {
                        pair.kind() == "element_value_pair"
                            && pair
                                .child_by_field_name("key")
                                .is_some_and(|key| self.file.text_of(key) == "answer")
                    })
                })
        })
    }

    /// What `containerOf` of the class's `@Immutable` names, and the type parameters with `@ImmutableTypeParameter`.
    fn immutable_marks(&self, declaration: Node) -> (Vec<String>, Vec<String>) {
        use super::model::flag::{IMMUTABLE_NAME, IMMUTABLE_PARAMETER_NAME};
        fn annotations(holder: Node<'_>) -> impl Iterator<Item = Node<'_>> {
            children(holder)
                .into_iter()
                .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
        }
        let named = |annotation: &Node, wanted: &str| {
            annotation.child_by_field_name("name").is_some_and(|name| {
                let written = self.file.text_of(name);
                wanted.ends_with(written.rsplit('.').next().unwrap_or(written))
                    && self.class_name(declaration, written).as_deref() == Some(wanted)
            })
        };
        let mut held = Vec::new();
        let marked = super::super::helpers::modifiers(declaration)
            .into_iter()
            .flat_map(annotations)
            .find(|annotation| named(annotation, IMMUTABLE_NAME));
        for pair in marked
            .and_then(|annotation| annotation.child_by_field_name("arguments"))
            .map_or_default(children)
        {
            let key = pair.child_by_field_name("key").map(|key| self.file.text_of(key));
            if pair.kind() == "element_value_pair" && key == Some("containerOf") {
                crate::engine::source::walk(pair, |part| {
                    if part.kind() == "string_literal" {
                        held.extend(super::expr::literal_text(self.file, part));
                    }
                });
            }
        }
        let strict = children(declaration)
            .into_iter()
            .filter(|child| child.kind() == "type_parameters")
            .flat_map(children)
            .filter(|parameter| {
                parameter.kind() == "type_parameter"
                    && annotations(*parameter).any(|annotation| named(&annotation, IMMUTABLE_PARAMETER_NAME))
            })
            .filter_map(|parameter| {
                children(parameter)
                    .into_iter()
                    .find(|c| matches!(c.kind(), "type_identifier" | "identifier"))
            })
            .map(|name| self.file.text_of(name).to_string())
            .collect();
        (held, strict)
    }

    /// The element types the `@Target` of an annotation type lists.
    fn targets(&self, declaration: Node) -> Option<u16> {
        if declaration.kind() != "annotation_type_declaration" {
            return None;
        }
        let holder = super::super::helpers::modifiers(declaration)?;
        let target = children(holder).into_iter().find(|annotation| {
            annotation.kind() == "annotation"
                && annotation.child_by_field_name("name").is_some_and(|name| {
                    self.class_name(declaration, self.file.text_of(name)).as_deref()
                        == Some("java.lang.annotation.Target")
                })
        })?;
        let mut bits = 0;
        crate::engine::source::walk(target.child_by_field_name("arguments")?, |part| {
            if part.kind() == "identifier" {
                bits |= super::model::target::bit(self.file.text_of(part));
            }
        });
        Some(bits)
    }

    /// The classes a sealed declaration permits: the ones it lists, else the ones in its file that extend it directly.
    fn permitted(&self, declaration: Node, name: &str, listed: &[Type]) -> Option<Vec<String>> {
        let modifiers = children(declaration)
            .into_iter()
            .find(|child| child.kind() == "modifiers")?;
        if !self
            .file
            .text_of(modifiers)
            .split_whitespace()
            .any(|word| word == "sealed")
        {
            return None;
        }
        if !listed.is_empty() {
            return Some(listed.iter().map(Type::name).collect());
        }
        let mut found = Vec::new();
        let mut root = declaration;
        while let Some(parent) = root.up() {
            root = parent;
        }
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if TYPE_DECLARATIONS.contains(&node.kind()) && node.id() != declaration.id() {
                let above = ["superclass", "interfaces", "extends_interfaces"]
                    .into_iter()
                    .filter_map(|field| {
                        node.child_by_field_name(field)
                            .or_else(|| children(node).into_iter().find(|child| child.kind() == field))
                    });
                let mut names = above.flat_map(|holder| {
                    let list = children(holder)
                        .into_iter()
                        .find(|child| child.kind() == "type_list")
                        .unwrap_or(holder);
                    let mut cursor = list.walk();
                    list.named_children(&mut cursor)
                        .filter_map(|written| self.written(written, true))
                        .map(|kind| kind.name())
                        .collect::<Vec<_>>()
                });
                if names.any(|above| above == name) {
                    found.extend(self.scope.names.get(&node.id()).cloned());
                }
            }
            stack.extend(children(node));
        }
        Some(found)
    }

    /// Whether an expression has the shape of a constant expression; the fields it reads are collected.
    pub fn constant_shape(&self, expression: Node, uses: &mut Vec<(String, String)>) -> bool {
        let all = |uses: &mut Vec<(String, String)>| {
            crate::engine::source::named_children(expression)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .all(|part| self.constant_shape(part, uses))
        };
        match expression.kind() {
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal"
            | "character_literal"
            | "string_literal"
            | "true"
            | "false" => true,
            "parenthesized_expression"
            | "binary_expression"
            | "ternary_expression"
            | "unary_expression"
            | "array_initializer" => all(uses),
            "cast_expression" => {
                let simple = expression.field("type").is_some_and(|written| {
                    matches!(written.kind(), "integral_type" | "floating_point_type" | "boolean_type")
                        || matches!(self.file.text_of(written), "String" | "java.lang.String")
                });
                simple
                    && expression
                        .field("value")
                        .is_some_and(|value| self.constant_shape(value, uses))
            }
            "identifier" => {
                uses.push((String::new(), self.file.text_of(expression).to_string()));
                true
            }
            "field_access" | "scoped_identifier" => {
                let written: String = self.file.text_of(expression).split_whitespace().collect();
                let Some((owner, name)) = written.rsplit_once('.') else {
                    return false;
                };
                if !owner
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
                {
                    return false;
                }
                let Some(owner) = self.class_name(expression, owner) else {
                    return false;
                };
                uses.push((owner, name.to_string()));
                true
            }
            _ => false,
        }
    }

    /// The value of a final primitive numeric field whose initializer is a constant expression, in the form
    /// `Field::number` keeps: the value itself, or its IEEE bits for a `float` or `double`. Names in the
    /// initializer count once the index knows their fields, which the later member passes provide.
    fn field_number(&self, kind: &Type, value: Node) -> Option<i64> {
        use super::constant::Constant;
        let Type::Primitive(name) = kind else { return None };
        if !matches!(*name, "byte" | "short" | "int" | "char" | "long" | "float" | "double") {
            return None;
        }
        Some(match super::constant::cast(name, self.constant_number(value)?)? {
            Constant::Int(number) => i64::from(number),
            Constant::Long(number) => number,
            Constant::Char(number) => i64::from(number),
            Constant::Float(number) => i64::from(number.to_bits()),
            Constant::Double(number) => number.to_bits() as i64,
            Constant::Bool(_) => return None,
        })
    }
}
