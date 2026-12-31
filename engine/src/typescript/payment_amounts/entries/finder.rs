use super::serverless::{takes_an_event, type_name};
use super::{Entries, Handler, Kind, decorator_name, routes::inputs_of, top_function};
use crate::typescript::value_flow::{Function, Module, Top, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Class, FormalParameter, FunctionBody};
use oxc_semantic::NodeId;

const VERBS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "ALL", "default"];
const REQUEST_TYPES: [&str; 4] = ["Request", "NextRequest", "NextApiRequest", "FastifyRequest"];

enum ExportKind {
    Action,
    Route,
    Serverless,
}

struct ExportTarget<'s> {
    name: &'s str,
    local: &'s str,
    kind: ExportKind,
}

fn names_around(module: &Module, node: NodeId) -> Vec<String> {
    let nodes = module.semantic.nodes();
    let mut names = Vec::new();
    for above in std::iter::once(node).chain(nodes.ancestor_ids(node)) {
        match nodes.kind(above) {
            AstKind::Function(function) => names.extend(function.id.iter().map(|id| id.name.to_string())),
            AstKind::VariableDeclarator(declarator) => {
                names.extend(declarator.id.get_binding_identifier().map(|id| id.name.to_string()));
            }
            AstKind::ObjectProperty(property) => names.extend(key_name(&property.key)),
            AstKind::MethodDefinition(method) => names.extend(key_name(&method.key)),
            _ => {}
        }
    }
    names
}

fn takes_a_request(function: Function) -> bool {
    let parameters = &function.parameters().items;
    let name = |at: usize| {
        let parameter: &FormalParameter = parameters.get(at)?;
        parameter.pattern.get_binding_identifier().map(|id| id.name.as_str())
    };
    let answered = matches!(name(0), Some("req" | "request")) && matches!(name(1), Some("res" | "reply" | "response"));
    let typed = parameters.first().and_then(|parameter| type_name(parameter));
    answered || typed.is_some_and(|name| REQUEST_TYPES.contains(&name))
}

fn function_node(function: Function) -> NodeId {
    match function {
        Function::Declared(function) => function.node_id.get(),
        Function::Arrow(arrow) => arrow.node_id.get(),
    }
}

fn has_directive(body: Option<&FunctionBody>, wanted: &str) -> bool {
    body.is_some_and(|body| {
        body.directives
            .iter()
            .any(|directive| directive.directive.as_str() == wanted)
    })
}

pub(super) struct Finder<'e, 'a> {
    pub(super) module: usize,
    source: &'e Module<'a>,
    pub(super) found: &'e mut Entries<'a>,
}

impl<'a> Finder<'_, 'a> {
    pub(super) fn add(&mut self, function: Function<'a>, kind: Kind, node: NodeId) -> &mut Handler<'a> {
        let span = function.span();
        let module = self.module;
        let handlers = &mut self.found.handlers;
        let known = handlers
            .iter()
            .position(|one| one.module == module && one.function.span() == span);
        let at = known.unwrap_or_else(|| {
            handlers.push(Handler {
                module,
                function,
                kind,
                names: names_around(self.source, node),
                gates: Vec::new(),
                decorators: Vec::new(),
                schemas: Vec::new(),
                class: None,
            });
            handlers.len() - 1
        });
        if kind != Kind::Request {
            handlers[at].kind = kind;
        }
        &mut handlers[at]
    }

    fn collect_export(&mut self, target: ExportTarget<'_>) {
        let mut gates = Vec::new();
        let schemas = match self.source.tops.get(target.local) {
            Some(Top::Variable(declarator)) => declarator.init.as_ref().map_or_else(Vec::new, |init| inputs_of(init)),
            _ => Vec::new(),
        };
        let Some((function, typed_handler)) = top_function(self.source, target.local, &mut gates) else {
            return;
        };
        if matches!(target.kind, ExportKind::Serverless) && !typed_handler && !takes_an_event(function) {
            return;
        }
        let kind = match target.kind {
            ExportKind::Action => Kind::Caller,
            ExportKind::Route | ExportKind::Serverless => Kind::Request,
        };
        let handler = self.add(function, kind, function_node(function));
        handler.gates.extend(gates);
        handler.schemas.extend(schemas);
        handler.names.push(target.name.to_string());
    }

    fn exports(&mut self) {
        let path = self.source.path.to_string_lossy().replace('\\', "/");
        let file = path.rsplit('/').next().unwrap_or_default();
        let stem = file.split('.').next().unwrap_or_default();
        let is_route = matches!(stem, "route" | "+server") || path.contains("/pages/api/");
        let is_action = self
            .source
            .program
            .directives
            .iter()
            .any(|one| one.directive.as_str() == "use server");
        let exported: Vec<(String, String)> = self
            .source
            .exported_names()
            .map(|(name, local)| (name.to_string(), local.to_string()))
            .collect();
        for (name, local) in exported {
            let kind = if is_action {
                ExportKind::Action
            } else if is_route && VERBS.contains(&name.as_str()) {
                ExportKind::Route
            } else if name == "handler" {
                ExportKind::Serverless
            } else {
                continue;
            };
            self.collect_export(ExportTarget {
                name: &name,
                local: &local,
                kind,
            });
        }
    }

    fn method(&mut self, class: &'a Class<'a>) {
        for element in &class.body.body {
            let oxc_ast::ast::ClassElement::MethodDefinition(method) = element else {
                continue;
            };
            let decorated = method.value.params.items.iter().any(|parameter| {
                parameter
                    .decorators
                    .iter()
                    .any(|one| matches!(decorator_name(&one.expression), Some("Body" | "Query" | "Param")))
            });
            if decorated {
                let node = method.value.node_id.get();
                let decorators = method
                    .decorators
                    .iter()
                    .chain(&class.decorators)
                    .map(|one| &one.expression);
                let handler = self.add(Function::Declared(&method.value), Kind::Nest, node);
                handler.decorators.extend(decorators);
                handler.class = Some(class);
                handler.names.extend(class.id.iter().map(|id| id.name.to_string()));
            }
        }
    }
}

pub fn collect<'a>(module: usize, source: &Module<'a>, found: &mut Entries<'a>) {
    let mut finder = Finder { module, source, found };
    finder.exports();
    for node in source.semantic.nodes().iter() {
        match node.kind() {
            AstKind::CallExpression(call) => finder.call(call),
            AstKind::Class(class) => finder.method(class),
            AstKind::Function(function) => {
                let found = Function::Declared(function);
                if has_directive(function.body.as_deref(), "use server") {
                    finder.add(found, Kind::Caller, node.id());
                } else if takes_a_request(found) {
                    finder.add(found, Kind::Request, node.id());
                }
            }
            AstKind::ArrowFunctionExpression(arrow) => {
                let found = Function::Arrow(arrow);
                if has_directive(found.body(), "use server") {
                    finder.add(found, Kind::Caller, node.id());
                } else if takes_a_request(found) {
                    finder.add(found, Kind::Request, node.id());
                }
            }
            _ => {}
        }
    }
}

pub fn registered<'a>(module: usize, function: Function<'a>, source: &Module<'a>, found: &mut Entries<'a>) {
    Finder { module, source, found }.add(function, Kind::Request, function_node(function));
}
