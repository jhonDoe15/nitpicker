//! What one file's walk shares: the tree, its scopes, the compiler's answers, the effects found so far, and
//! the facts each function captures where it is created.
use super::effects::Effects;
use super::facts::Fact;
use crate::typescript::ParsedFile;
use crate::typescript::rules::logic_terms::ValueModel;
use crate::typescript::rules::runtime::globals::{arguments_owner, is_built_in_value};
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{symbol_flags, type_flags};
use oxc_semantic::Semantic;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub struct Scan<'s, 'a> {
    pub view: &'s View,
    pub scopes: &'s Scopes<'a, 's>,
    pub file: &'s ParsedFile<'a>,
    /// The compiler's answers; none for a file outside the TypeScript project, whose every type is unknown.
    pub types: Option<&'s RefCell<Types>>,
    /// Names written after their declaration and imported names; unresolved names are asked about lazily.
    pub reassigned: HashSet<String>,
    pub unresolved: HashSet<String>,
    pub library: RefCell<HashMap<String, bool>>,
    pub effects: RefCell<HashMap<u32, Rc<Effects>>>,
    pub captured: RefCell<HashMap<u32, Vec<Fact>>>,
    plain: RefCell<HashMap<u32, bool>>,
    pub found: RefCell<Vec<(u32, u32, String)>>,
    /// The conditions already reported, which an outer chain or an inner one of its own may reach again.
    pub reported: RefCell<HashSet<u32>>,
}

/// `inside`: the node and the syntax below it, not entering the functions nested in it.
pub fn inside<'v>(root: Node<'v>) -> Vec<Node<'v>> {
    walk(root, &|node| !(is_function(node) && node != root))
}

/// `outsideFunctions`: the syntax of an expression outside the functions in it; none when it is a function.
pub fn outside_functions<'v>(root: Node<'v>) -> Vec<Node<'v>> {
    walk(root, &|node| !is_function(node))
}

fn walk<'v>(root: Node<'v>, enters: &dyn Fn(Node<'v>) -> bool) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        if enters(node) {
            pending.extend(node.children().into_iter().rev());
        }
    }
    found
}

/// `patternNames`: every identifier written in the pattern, type annotations and defaults too.
pub fn pattern_names(pattern: Node) -> Vec<String> {
    inside(pattern)
        .into_iter()
        .filter(|node| node.is("Identifier"))
        .filter_map(|node| node.name().map(|name| name.into_owned()))
        .collect()
}

impl<'s, 'a> Scan<'s, 'a> {
    pub fn new(
        view: &'s View,
        scopes: &'s Scopes<'a, 's>,
        semantic: &'s Semantic<'a>,
        file: &'s ParsedFile<'a>,
        types: Option<&'s RefCell<Types>>,
    ) -> Scan<'s, 'a> {
        let scoping = semantic.scoping();
        let mut reassigned = HashSet::new();
        for symbol in scoping.symbol_ids() {
            let written = scoping
                .get_resolved_references(symbol)
                .any(|reference| reference.is_write());
            if written || scoping.symbol_flags(symbol).is_import() {
                reassigned.insert(scoping.symbol_name(symbol).to_string());
            }
        }
        let unresolved = scoping
            .root_unresolved_references()
            .keys()
            .map(|name| name.to_string())
            .collect();
        let scan = Scan {
            view,
            scopes,
            file,
            types,
            reassigned,
            unresolved,
            library: RefCell::new(HashMap::new()),
            effects: RefCell::new(HashMap::new()),
            captured: RefCell::new(HashMap::new()),
            plain: RefCell::new(HashMap::new()),
            found: RefCell::new(Vec::new()),
            reported: RefCell::new(HashSet::new()),
        };
        scan.ask_plain_properties();
        scan
    }

    pub fn text(&self, node: Node) -> &'s str {
        self.file
            .text
            .get(node.start() as usize..node.end() as usize)
            .unwrap_or_default()
    }

    pub fn line(&self, node: Node) -> String {
        self.file.lines.line(node.start()).to_string()
    }

    /// `mutableNames`: names a call could change. ESLint declares the built-in globals of the latest ECMAScript
    /// version, `arguments` in non-arrow functions, and the scope manager's library names (an unresolved name the
    /// compiler finds in a default library), so none of those is one of them.
    pub fn is_mutable(&self, name: &str) -> bool {
        if self.reassigned.contains(name) {
            return true;
        }
        if !self.unresolved.contains(name) {
            return false;
        }
        if let Some(known) = self.library.borrow().get(name) {
            return !known;
        }
        let library = self.is_library_global(name);
        self.library.borrow_mut().insert(name.to_string(), library);
        !library
    }

    fn is_library_global(&self, name: &str) -> bool {
        let through = self.scopes.through(name);
        if name == "arguments" {
            return through.iter().all(|identifier| arguments_owner(*identifier).is_some());
        }
        if is_built_in_value(name) {
            return true;
        }
        let Some(identifier) = through.into_iter().next() else {
            return false;
        };
        let Some(mut types) = self.types.map(RefCell::borrow_mut) else {
            return false;
        };
        let Some(handle) = types.handle_at(None, identifier.start(), identifier.end()) else {
            return false;
        };
        let found = types.session.symbol_at(&handle);
        let Some(symbol) = types.answered(found.map(Some)).flatten() else {
            return false;
        };
        symbol
            .declarations
            .iter()
            .any(|declaration| types.file_kind(declaration).default_library)
    }

    /// The parts of the type at a node when it is a union, or the type alone (`partsOf`).
    pub fn type_parts(&self, node: Node) -> Vec<Type> {
        let Some(mut types) = self.types.map(RefCell::borrow_mut) else {
            return Vec::new();
        };
        let Some(kind) = types.type_at(node.start(), node.end()) else {
            return Vec::new();
        };
        if kind.flags & type_flags::UNION == 0 {
            return vec![kind];
        }
        types.parts(&kind).to_vec()
    }

    pub fn is_union(&self, node: Node) -> bool {
        let Some(mut types) = self.types.map(RefCell::borrow_mut) else {
            return false;
        };
        types
            .type_at(node.start(), node.end())
            .is_some_and(|kind| kind.flags & type_flags::UNION != 0)
    }

    /// Whether every part of the node's type has one of the flags.
    pub fn is_typed(&self, node: Node, flags: u32) -> bool {
        self.types.is_some() && self.type_parts(node).iter().all(|part| part.flags & flags != 0)
    }

    /// Asks once for the symbol of every property read in the file: a read of a property that is not plain data
    /// by the type checker may run code or change. A read through an index signature is not plain: TypeScript 7
    /// answers it with the signature's `__index` symbol where TypeScript 6 answers none.
    fn ask_plain_properties(&self) {
        let Some(mut types) = self.types.map(RefCell::borrow_mut) else {
            return;
        };
        let reads: Vec<Node> = self
            .view
            .nodes()
            .filter(|node| super::is_read_of_property(*node))
            .collect();
        let mut asked = Vec::new();
        let mut handles = Vec::new();
        for read in reads {
            let Some(name) = read.node("property") else { continue };
            match types.handle_at(None, name.start(), name.end()) {
                Some(handle) => {
                    asked.push(read.index);
                    handles.push(handle);
                }
                None => types.refuse("no compiler node for a property name"),
            }
        }
        if handles.is_empty() {
            return;
        }
        let found = types.session.symbols_at(&handles);
        let symbols = types.answered(found);
        let mut plain = self.plain.borrow_mut();
        for (index, symbol) in asked.into_iter().zip(symbols) {
            let named = symbol.filter(|symbol| symbol.name != "__index");
            let flags = named.map_or(0, |symbol| symbol.flags);
            plain.insert(
                index,
                flags & symbol_flags::PROPERTY != 0 && flags & symbol_flags::ACCESSOR == 0,
            );
        }
    }

    /// `unsteadyReads(root).length > 0`.
    pub fn has_unsteady_read(&self, root: Node) -> bool {
        !self.unsteady_reads(root).is_empty()
    }

    /// `unsteadyReads`; without types no read is known to be unsteady.
    pub fn unsteady_reads(&self, root: Node<'s>) -> Vec<Node<'s>> {
        if self.types.is_none() {
            return Vec::new();
        }
        let plain = self.plain.borrow();
        inside(root)
            .into_iter()
            .filter(|node| super::is_read_of_property(*node) && !plain.get(&node.index).copied().unwrap_or(false))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Holder {
    Text,
    List,
    Collection,
}

const INDEX_SEARCHES: [(&str, &[Holder]); 5] = [
    ("indexOf", &[Holder::Text, Holder::List]),
    ("lastIndexOf", &[Holder::Text, Holder::List]),
    ("findIndex", &[Holder::List]),
    ("findLastIndex", &[Holder::List]),
    ("search", &[Holder::Text]),
];

fn is_typed_array(name: &str) -> bool {
    let name = name.strip_prefix("Big").unwrap_or(name);
    let Some(rest) = ["Int", "Uint", "Float"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
    else {
        return false;
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && matches!(&rest[digits..], "Array" | "ClampedArray")
}

fn is_math(call: Node, name: &str) -> bool {
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    let object = callee
        .node("object")
        .filter(|object| object.is("Identifier"))
        .and_then(|object| object.name());
    let property = callee
        .node("property")
        .filter(|property| property.is("Identifier"))
        .and_then(|property| property.name());
    object.as_deref() == Some("Math") && property.as_deref() == Some(name)
}

impl<'s> Scan<'s, '_> {
    fn holder_of_part(&self, part: &Type) -> Option<Holder> {
        let mut types = self.types?.borrow_mut();
        if part.flags & type_flags::STRING_LIKE != 0 {
            return Some(Holder::Text);
        }
        if types.is_array_type(part) || types.is_tuple_type(part) {
            return Some(Holder::List);
        }
        let name = types.symbol(part).map(|symbol| symbol.name.clone()).unwrap_or_default();
        if matches!(name.as_str(), "Map" | "Set" | "ReadonlyMap" | "ReadonlySet") {
            return Some(Holder::Collection);
        }
        is_typed_array(&name).then_some(Holder::List)
    }

    /// `kindOf`: what every part of the object's non-nullable type holds, when they agree.
    fn holder_of(&self, object: Node) -> Option<Holder> {
        let parts = self
            .types?
            .borrow_mut()
            .non_nullable_members(object.start(), object.end())?;
        let mut kinds: Vec<Option<Holder>> = Vec::new();
        for part in &parts {
            let kind = self.holder_of_part(part);
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        if kinds.len() == 1 { kinds[0] } else { None }
    }

    fn member_model(&self, node: Node) -> Option<ValueModel> {
        let property = node.node("property").filter(|property| property.is("Identifier"))?;
        if node.flag("computed") || node.flag("optional") {
            return None;
        }
        let name = property.name()?;
        let kind = self.holder_of(node.node("object")?);
        let is_length = name == "length" && matches!(kind, Some(Holder::Text | Holder::List));
        (is_length || (name == "size" && kind == Some(Holder::Collection))).then_some(ValueModel::Size)
    }

    fn is_index_search(&self, call: Node) -> bool {
        let Some(callee) = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
        else {
            return false;
        };
        let Some(name) = callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name())
        else {
            return false;
        };
        let Some((_, kinds)) = INDEX_SEARCHES.iter().find(|(search, _)| *search == name) else {
            return false;
        };
        let kind = callee.node("object").and_then(|object| self.holder_of(object));
        kind.is_some_and(|kind| kinds.contains(&kind))
    }

    /// `modelOf` of `value-models.mts`.
    pub fn model_of(&self, node: Node) -> Option<ValueModel> {
        self.types?;
        if node.is("MemberExpression") {
            return self.member_model(node);
        }
        if !node.is("CallExpression") || node.flag("optional") {
            return None;
        }
        let arguments = node.nodes("arguments").len();
        if is_math(node, "abs") && arguments == 1 {
            return Some(ValueModel::Absolute);
        }
        if is_math(node, "random") && arguments == 0 {
            return Some(ValueModel::Random);
        }
        self.is_index_search(node).then_some(ValueModel::Index)
    }
}
