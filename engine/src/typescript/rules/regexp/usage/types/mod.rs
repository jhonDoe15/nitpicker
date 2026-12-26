//! `createTypeTracker` of eslint-plugin-regexp without TypeScript's services, as the plugin runs under oxlint's
//! JavaScript plugin host: the type of an expression worked out from literals, operators, variables, JSDoc and the
//! built-ins it knows. A step the engine cannot take as the plugin does marks the tracker unsure, and the file goes
//! back to ESLint.
mod calls;
mod data;
mod jsdoc;
mod nodes;
mod tables;

use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use data::{Return, Thunk, Ty, Typer, fixed, function, has, of_node};
pub use jsdoc::Comments;
use nodes::{array_of, literal, object_of, param_path, unknown_function};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use tables::Builtin;

/// How deep `getType` may recurse before the engine stops and leaves the file to ESLint, well short of where
/// JavaScript's stack would overflow and the plugin would read no type.
const MAX_DEPTH: usize = 400;

pub struct Tracker<'t, 'a, 'v> {
    scopes: &'t Scopes<'a, 'v>,
    comments: &'t Comments<'t>,
    /// The names of the global object the file's global scope declares.
    globals: &'t [String],
    cache: RefCell<HashMap<u32, Option<Ty<'v>>>>,
    depth: Cell<usize>,
    pub unsure: Cell<bool>,
}

impl<'v> Typer<'v> for Tracker<'_, '_, 'v> {
    fn type_of(&self, node: Node<'v>) -> Option<Ty<'v>> {
        self.get(node)
    }
}

fn argument_thunks(node: Node<'_>) -> Vec<Option<Thunk<'_>>> {
    node.nodes("arguments")
        .into_iter()
        .map(|argument| (!argument.is("SpreadElement")).then(|| of_node(argument)))
        .collect()
}

impl<'t, 'a, 'v> Tracker<'t, 'a, 'v> {
    pub fn new(scopes: &'t Scopes<'a, 'v>, comments: &'t Comments<'t>, globals: &'t [String]) -> Self {
        Tracker {
            scopes,
            comments,
            globals,
            cache: RefCell::new(HashMap::new()),
            depth: Cell::new(0),
            unsure: Cell::new(false),
        }
    }

    /// `isString`.
    pub fn is_string(&self, node: Node<'v>) -> bool {
        has(self.get(node).as_ref(), "String")
    }

    /// `getType`, cached per node; a node asked again while its type is being worked out has none.
    fn get(&self, node: Node<'v>) -> Option<Ty<'v>> {
        if let Some(found) = self.cache.borrow().get(&node.index) {
            return found.clone();
        }
        self.cache.borrow_mut().insert(node.index, None);
        if self.depth.get() >= MAX_DEPTH {
            self.unsure.set(true);
            return None;
        }
        self.depth.set(self.depth.get() + 1);
        let found = self.compute(node);
        self.depth.set(self.depth.get() - 1);
        self.cache.borrow_mut().insert(node.index, found.clone());
        found
    }

    fn read(&self, read: jsdoc::Read<'v>) -> Option<Ty<'v>> {
        read.unwrap_or_else(|()| {
            self.unsure.set(true);
            None
        })
    }

    fn doc(&self, node: Node<'v>) -> Option<jsdoc::Doc> {
        self.comments.find(node).map(|value| jsdoc::parse(&value))
    }

    /// `getTypeWithoutCache`.
    fn compute(&self, node: Node<'v>) -> Option<Ty<'v>> {
        if node.is("Literal") {
            return literal(node);
        }
        if node.is("TemplateLiteral") {
            return Some(Ty::Str);
        }
        let doc = self.doc(node);
        if let Some(doc) = &doc
            && doc
                .tag("type")
                .is_some_and(|tag| tag.kind.as_deref().is_some_and(|kind| !kind.is_empty()))
            && self.comments.paren_before(node.start())
        {
            self.unsure.set(true);
            return None;
        }
        if matches!(node.kind(), "ArrowFunctionExpression" | "FunctionExpression")
            && let Some(doc) = &doc
            && let Some(returned) = self.read(jsdoc::read(doc.tag("returns")))
        {
            return Some(function(Return::Lazy(fixed(Some(returned)))));
        }
        match node.kind() {
            "FunctionExpression" => Some(unknown_function()),
            "ArrowFunctionExpression" => match node.node("body") {
                Some(body) if !body.is("BlockStatement") => Some(function(Return::Lazy(of_node(body)))),
                _ => Some(unknown_function()),
            },
            "ArrayExpression" => Some(array_of(node)),
            "ObjectExpression" => Some(Ty::Object(Rc::new(object_of(self.scopes, node)))),
            "BinaryExpression" => self.binary(node),
            "UnaryExpression" => self.unary(node),
            "AssignmentExpression" => self.get(node.node("right")?),
            "SequenceExpression" => self.get(*node.nodes("expressions").last()?),
            "ChainExpression" => self.get(node.node("expression")?),
            "Identifier" => self.identifier(node),
            "NewExpression" => {
                let callee = node.node("callee").filter(|callee| !callee.is("Super"))?;
                self.get(callee)?.returns(self, None, &argument_thunks(node), true)
            }
            "CallExpression" | "TaggedTemplateExpression" => self.call(node),
            "MemberExpression" => {
                let object = node.node("object").filter(|object| !object.is("Super"))?;
                let name = self.member_name(node)?;
                self.get(object)?.property(self, &name)
            }
            _ => None,
        }
    }

    /// The property a member reads as the tracker names it: a written name, or `0` for a numeric index.
    fn member_name(&self, member: Node<'v>) -> Option<String> {
        let property = member.node("property")?;
        if !member.flag("computed") {
            return property
                .is("Identifier")
                .then(|| property.name().map(Cow::into_owned))
                .flatten();
        }
        has(self.get(property).as_ref(), "Number").then(|| "0".to_string())
    }

    fn call(&self, node: Node<'v>) -> Option<Ty<'v>> {
        let arguments = if node.is("CallExpression") {
            argument_thunks(node)
        } else {
            Vec::new()
        };
        let callee = node.node(if node.is("CallExpression") { "callee" } else { "tag" })?;
        if callee.is("MemberExpression") {
            let object = callee.node("object").filter(|object| !object.is("Super"))?;
            let name = self.member_name(callee)?;
            if name == "toString" || name == "toLocaleString" {
                return Some(Ty::Str);
            }
            let object_type = self.get(object)?;
            let method = object_type.property(self, &name)?;
            return method.returns(self, Some(fixed(Some(object_type))), &arguments, false);
        }
        if callee.is("Super") {
            return None;
        }
        self.get(callee)?.returns(self, None, &arguments, false)
    }

    fn identifier(&self, node: Node<'v>) -> Option<Ty<'v>> {
        let Some(symbol) = self.scopes.declared_named(node) else {
            let name = node.name()?;
            return (tables::is_global_name(&name) && self.globals.iter().any(|known| *known == name))
                .then(|| Ty::Global.property(self, &name))
                .flatten();
        };
        let mut definitions = self.scopes.defs(symbol);
        if definitions.len() != 1 {
            return None;
        }
        let definition = definitions.pop()?;
        match definition.kind {
            DefKind::Variable => {
                if let Some(doc) = self.doc(definition.node) {
                    if let Some(found) = self.read(jsdoc::read(doc.tag("type"))) {
                        return Some(found);
                    }
                    if let Some(returned) = self.read(jsdoc::read(doc.tag("returns"))) {
                        return Some(function(Return::Lazy(fixed(Some(returned)))));
                    }
                }
                let declaration = definition.node.parent()?;
                if declaration.text("kind").as_deref() != Some("const") {
                    return None;
                }
                if let Some(init) = definition.node.node("init") {
                    return self.get(init);
                }
                let statement = declaration.parent()?;
                match statement.kind() {
                    "ForOfStatement" => self.get(statement.node("right")?)?.iterate(self),
                    "ForInStatement" => Some(Ty::Str),
                    _ => None,
                }
            }
            DefKind::Parameter => self.parameter(definition.node, definition.name),
            DefKind::FunctionName => {
                if let Some(doc) = self.doc(definition.node)
                    && let Some(returned) = self.read(jsdoc::read(doc.tag("returns")))
                {
                    return Some(function(Return::Lazy(fixed(Some(returned)))));
                }
                Some(unknown_function())
            }
            _ => None,
        }
    }

    fn parameter(&self, function_node: Node<'v>, name: Node<'v>) -> Option<Ty<'v>> {
        if let Some(doc) = self.doc(function_node) {
            let path = param_path(self.scopes, name.name().map(Cow::into_owned), name);
            if let Some(found) = self.read(jsdoc::read(doc.param(&path))) {
                return Some(found);
            }
        }
        let parent = name.parent()?;
        match parent.kind() {
            "RestElement" => match parent.parent()?.kind() {
                "ArrayPattern" | "FunctionExpression" | "FunctionDeclaration" | "ArrowFunctionExpression" => {
                    Some(calls::unknown_array())
                }
                "ObjectPattern" => calls::call(Builtin::UnknownObject, self, None, &[], false),
                _ => None,
            },
            "AssignmentPattern" => self.get(parent.node("right")?),
            _ => None,
        }
    }
}
