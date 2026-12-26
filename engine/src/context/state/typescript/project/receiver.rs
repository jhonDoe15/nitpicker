use super::classes::{Chain, Classes};
use super::summary::{binding, class_name, parameter_properties, text};
use crate::context::state::typescript::owners::members;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

#[derive(Clone, PartialEq)]
pub enum Receiver {
    This(usize),
    Exact(usize),
    Typed(usize),
    Plain,
    Unknown,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Verdict {
    Ours,
    NotOurs,
    Unsure,
}

pub fn judge(classes: &Classes, receiver: &Receiver, owner: usize) -> Verdict {
    let (class, typed, this) = match receiver {
        Receiver::This(class) => (*class, false, true),
        Receiver::Exact(class) => (*class, false, false),
        Receiver::Typed(class) => (*class, true, false),
        Receiver::Plain => return Verdict::NotOurs,
        Receiver::Unknown => return Verdict::Unsure,
    };
    match classes.inherits(class, owner) {
        Chain::Holds => Verdict::Ours,
        Chain::Unknown => Verdict::Unsure,
        Chain::Misses => {
            let inherited = !matches!(classes.inherits(owner, class), Chain::Misses);
            let shaped = typed && !classes.list[class].nominal;
            if shaped || ((typed || this) && inherited) {
                Verdict::Unsure
            } else {
                Verdict::NotOurs
            }
        }
    }
}

fn referenced(kind: Node) -> Option<String> {
    match kind.kind() {
        "TSTypeReference" => text(kind, "typeName"),
        "TSUnionType" => {
            let empty = |it: &Node| matches!(it.kind(), "TSNullKeyword" | "TSUndefinedKeyword");
            let types: Vec<Node> = kind.nodes("types").into_iter().filter(|it| !empty(it)).collect();
            match types.as_slice() {
                [only] => referenced(*only),
                _ => None,
            }
        }
        _ => None,
    }
}

type Scope = (u32, String);

fn scope(node: Node) -> Scope {
    (node.start(), node.kind().to_string())
}

fn encloses(kind: &str) -> bool {
    let block = matches!(
        kind,
        "Program" | "BlockStatement" | "StaticBlock" | "SwitchStatement" | "CatchClause"
    );
    block || kind.starts_with("For") || kind.contains("Function")
}

fn hoists(kind: &str) -> bool {
    matches!(kind, "Program" | "StaticBlock") || kind.contains("Function")
}

fn this_parameter(function: Node) -> Option<Node> {
    function
        .nodes("params")
        .into_iter()
        .find(|it| it.text("name").is_some_and(|name| name == "this"))
}

pub struct Bindings<'c> {
    classes: &'c Classes,
    pub file: usize,
    found: HashMap<(Scope, String), Receiver>,
}

impl<'c> Bindings<'c> {
    fn class(&self, name: Option<String>, made: impl Fn(usize) -> Receiver) -> Receiver {
        name.and_then(|name| self.classes.named(self.file, &name))
            .map_or(Receiver::Unknown, made)
    }

    pub fn annotated(&self, node: Node) -> Option<Receiver> {
        let kind = node.node("typeAnnotation")?.node("typeAnnotation")?;
        Some(self.class(referenced(kind), Receiver::Typed))
    }

    fn value(&self, node: Node) -> Receiver {
        match node.kind() {
            "NewExpression" => self.class(text(node, "callee"), Receiver::Exact),
            "ObjectExpression" | "ArrayExpression" => Receiver::Plain,
            _ => Receiver::Unknown,
        }
    }

    fn bind(&mut self, scope: &Scope, name: String, receiver: &Receiver) {
        let entry = self
            .found
            .entry((scope.clone(), name))
            .or_insert_with(|| receiver.clone());
        if *entry != *receiver {
            *entry = Receiver::Unknown;
        }
    }

    fn pattern(&mut self, scope: &Scope, node: Node, declared: Option<Receiver>) {
        if node.is("Identifier") {
            let name = node.text("name").unwrap_or_default().into_owned();
            let receiver = self.annotated(node).or(declared).unwrap_or(Receiver::Unknown);
            self.bind(scope, name, &receiver);
            return;
        }
        for inner in node.subtree().filter(|it| it.is("Identifier")) {
            let name = inner.text("name").unwrap_or_default().into_owned();
            self.bind(scope, name, &Receiver::Unknown);
        }
    }

    pub fn of(classes: &'c Classes, file: usize, program: Node) -> Bindings<'c> {
        let mut found = Bindings {
            classes,
            file,
            found: HashMap::new(),
        };
        for node in program.descendants() {
            match node.kind() {
                "VariableDeclarator" => {
                    let kind = node.parent().and_then(|it| it.text("kind"));
                    let fixed = kind.as_ref().is_some_and(|it| it == "const");
                    let wide = kind.as_ref().is_some_and(|it| it == "var");
                    let holds = |it: &Node| if wide { hoists(it.kind()) } else { encloses(it.kind()) };
                    let value = node.node("init").filter(|_| fixed).map(|it| found.value(it));
                    if let Some((at, id)) = node.ancestors().find(holds).zip(node.node("id")) {
                        found.pattern(&scope(at), id, value);
                    }
                }
                kind if kind.contains("Function") => {
                    for parameter in node.nodes("params") {
                        let inner = binding(parameter).filter(|_| parameter.is("TSParameterProperty"));
                        found.pattern(&scope(node), inner.unwrap_or(parameter), None);
                    }
                }
                "CatchClause" => {
                    node.node("param")
                        .into_iter()
                        .for_each(|it| found.pattern(&scope(node), it, None));
                }
                _ => {}
            }
        }
        found
    }

    fn name(&self, node: Node) -> Receiver {
        let name = node.text("name").unwrap_or_default().into_owned();
        let mut scopes = node.ancestors().filter(|it| encloses(it.kind()));
        let bound = scopes.find_map(|it| self.found.get(&(scope(it), name.clone())));
        bound
            .cloned()
            .unwrap_or_else(|| self.class(Some(name), Receiver::Exact))
    }

    fn this(&self, node: Node) -> Receiver {
        let mut current = node.parent();
        while let Some(at) = current {
            match at.kind() {
                "FunctionExpression" if at.parent().is_some_and(|it| it.is("MethodDefinition")) => {
                    if this_parameter(at).is_some() {
                        return self.declared_this(at);
                    }
                }
                "FunctionExpression" | "FunctionDeclaration" => return self.declared_this(at),
                "ClassDeclaration" | "ClassExpression" => return self.class(class_name(at), Receiver::This),
                _ => {}
            }
            current = at.parent();
        }
        Receiver::Unknown
    }

    fn declared_this(&self, function: Node) -> Receiver {
        this_parameter(function)
            .and_then(|it| self.annotated(it))
            .unwrap_or(Receiver::Unknown)
    }

    pub fn variable(&self, node: Node) -> bool {
        let name = node.text("name").unwrap_or_default().into_owned();
        let mut scopes = node.ancestors().filter(|it| encloses(it.kind()));
        scopes.any(|it| self.found.contains_key(&(scope(it), name.clone())))
    }

    fn property(&self, node: Node, name: &str) -> Receiver {
        let holder = node
            .ancestors()
            .find(|it| matches!(it.kind(), "ClassDeclaration" | "ClassExpression"));
        let Some(holder) = holder else { return Receiver::Unknown };
        let declared = members(holder).into_iter().filter(|it| it.is("PropertyDefinition"));
        let mut declared = declared.filter(|it| text(*it, "key").is_some_and(|key| key == name));
        let parameter = parameter_properties(holder).into_iter().filter_map(binding);
        let mut parameter = parameter.filter(|it| it.text("name").is_some_and(|key| key == name));
        let found = declared.next().and_then(|it| self.annotated(it));
        found
            .or_else(|| parameter.next().and_then(|it| self.annotated(it)))
            .unwrap_or(Receiver::Unknown)
    }

    pub fn of_object(&self, object: Node) -> Receiver {
        match object.kind() {
            "ThisExpression" => self.this(object),
            "Identifier" => self.name(object),
            "NewExpression" => self.value(object),
            "TSNonNullExpression" | "ParenthesizedExpression" => object
                .node("expression")
                .map_or(Receiver::Unknown, |it| self.of_object(it)),
            "MemberExpression" if object.node("object").is_some_and(|it| it.is("ThisExpression")) => {
                text(object, "property").map_or(Receiver::Unknown, |name| self.property(object, &name))
            }
            _ => Receiver::Unknown,
        }
    }
}
