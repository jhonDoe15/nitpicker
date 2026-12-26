//! Methods as PMD's `matchesSig` names them, and the calls they are compared with.
use super::super::eval::{Focus, Machine};
use super::super::value::Item;
use super::timed;
use super::types::{canonical, dotted};
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use crate::java::types::model::Type;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;
use tree_sitter::Node;

struct Signature {
    owner: String,
    name: String,
    /// Parameter types; `None` when any parameters do.
    parameters: Option<Vec<String>>,
}

thread_local! {
    static SIGNATURES: RefCell<FxHashMap<String, Option<Rc<Signature>>>> = RefCell::default();
}

fn signature(written: &str) -> Option<Rc<Signature>> {
    SIGNATURES.with(|cache| {
        if let Some(known) = cache.borrow().get(written) {
            return known.clone();
        }
        let read = Signature::read(written).map(Rc::new);
        cache.borrow_mut().insert(written.to_string(), read.clone());
        read
    })
}

impl Signature {
    fn read(written: &str) -> Option<Signature> {
        // A nested class may be written the binary way (`Map$Entry`); the index names it `Map.Entry`.
        let joined: String = written.split_whitespace().collect();
        let compact = dotted(&joined);
        let (owner, rest) = compact.split_once('#')?;
        let (name, parameters) = rest.strip_suffix(')')?.split_once('(')?;
        let parameters = match parameters {
            "_*" => None,
            "" => Some(Vec::new()),
            listed => Some(listed.split(',').map(str::to_string).collect()),
        };
        Some(Signature {
            owner: owner.to_string(),
            name: name.to_string(),
            parameters,
        })
    }

    /// Whether these are the types of all parameters.
    fn takes(&self, formals: &[Type]) -> bool {
        self.parameters.as_ref().is_none_or(|parameters| {
            let is_same = |(want, formal): (&String, &Type)| want == "_" || formal.erased().name() == *want;
            parameters.len() == formals.len() && parameters.iter().zip(formals).all(is_same)
        })
    }
}

/// What a call looks like to matchesSig.
pub struct CallFacts {
    pub qualifier: Type,
    pub exact: bool,
    pub name: String,
    pub formals: Vec<Type>,
    /// The written qualifier of a method call.
    pub object: Option<u32>,
}

const CALLS: &[&str] = &[
    "MethodCall",
    "ConstructorCall",
    "EnumConstant",
    "ExplicitConstructorInvocation",
];

fn given_arguments(call: Node) -> usize {
    call.field("arguments").map_or(0, |list| code_children(list).len())
}

impl Machine<'_, '_> {
    /// The method a call node resolves to, as matchesSig looks at it.
    pub fn call_facts(&self, id: u32) -> Option<Rc<CallFacts>> {
        if let Some(known) = self.calls.borrow().get(&id) {
            return known.clone();
        }
        let found = timed(|| self.find_call(id)).map(Rc::new);
        self.calls.borrow_mut().insert(id, found.clone());
        found
    }

    fn find_call(&self, id: u32) -> Option<CallFacts> {
        let node = &self.tree.nodes[id as usize];
        let source = node.source?;
        let is_method = match (node.name, source.kind()) {
            ("MethodCall", "method_invocation") => true,
            ("ConstructorCall", "object_creation_expression")
            | ("EnumConstant", "enum_constant")
            | ("ExplicitConstructorInvocation", "explicit_constructor_invocation") => false,
            _ => return None,
        };
        let (call, formals) = self.resolver.call_formals(source)?;
        let name = source.field("name").filter(|_| is_method);
        let has_object = is_method && source.field("object").is_some();
        let object = node.children.first().copied().filter(|_| has_object);
        let qualifier = if !is_method {
            Type::class(&call.declaring)
        } else if has_object {
            let written = object.and_then(|object| self.node_type(object));
            written.unwrap_or(call.receiver)
        } else {
            self.resolver.index.declared(&call.declaring)
        };
        let fallback = if is_method { "" } else { "new" };
        Some(CallFacts {
            qualifier,
            exact: !is_method || call.method.is_static,
            name: name.map_or(fallback, |name| self.file.text_of(name)).to_string(),
            formals,
            object,
        })
    }

    pub fn node_matches_sig(&self, id: u32, written: &str) -> bool {
        self.matches_sig(&Focus::on(&Item::Node(id)), written)
    }

    pub fn matches_sig(&self, focus: &Focus, written: &str) -> bool {
        let Some(Item::Node(id)) = focus.item else { return false };
        let node = &self.tree.nodes[*id as usize];
        let (Some(source), Some(wanted)) = (node.source, signature(written)) else {
            return false;
        };
        if !CALLS.contains(&node.name) || !self.is_named(node.name, source, &wanted.name) {
            return false;
        }
        let parameters = wanted.parameters.as_ref();
        if parameters.is_some_and(|parameters| parameters.len() != given_arguments(source)) {
            return false;
        }
        self.call_facts(*id)
            .is_some_and(|call| self.is_called_on(&call, &wanted.owner) && wanted.takes(&call.formals))
    }

    fn is_named(&self, kind: &str, call: Node, wanted: &str) -> bool {
        if wanted == "_" {
            return true;
        }
        if kind != "MethodCall" {
            return wanted == "new";
        }
        call.field("name").is_some_and(|name| self.file.text_of(name) == wanted)
    }

    fn is_called_on(&self, call: &CallFacts, owner: &str) -> bool {
        if owner == "_" {
            return true;
        }
        if call.exact {
            return call.qualifier.erased().name() == owner;
        }
        let has_name = canonical(&call.qualifier) || call.object.is_some_and(|object| self.bound_typed(object));
        has_name && self.kind_is(&call.qualifier, owner)
    }
}
