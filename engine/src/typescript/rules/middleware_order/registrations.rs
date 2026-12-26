//! What each Express app or router of a file registers, in order, when the order can be read: every registration is a
//! statement of the block that creates the app.
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::writes::imports::imported_bindings;

const METHODS: [&str; 10] = [
    "all", "delete", "get", "head", "options", "patch", "post", "put", "route", "use",
];

pub enum Step<'v> {
    /// `app.use(express.json())` with no path.
    Parser(Node<'v>),
    /// A route, or a `use` with a path or a router: the call and its handlers.
    Route(Node<'v>, Vec<Node<'v>>),
    /// Any other `app.use`.
    Use(Vec<Node<'v>>),
    /// A parser for some paths only.
    Scoped,
    /// The app handed to a function, which may register anything.
    Passed(Node<'v>),
}

pub struct App<'v> {
    pub router: bool,
    /// A parser is made somewhere it is not registered at once, so where it runs is not known.
    pub parser_elsewhere: bool,
    pub steps: Vec<Step<'v>>,
}

fn is_path(node: Node) -> bool {
    match node.kind() {
        "Literal" => node
            .text("value")
            .is_some_and(|value| value.starts_with('/') || value == "*"),
        "TemplateLiteral" => true,
        "ArrayExpression" => node.list("elements").into_iter().flatten().all(is_path),
        _ => false,
    }
}

/// `express()`, `express.Router()` or `Router()` from Express.
fn creates_app(init: Node, express: &[String]) -> bool {
    let Some(callee) = init.node("callee").filter(|_| init.is("CallExpression")) else {
        return false;
    };
    if callee.is("MemberExpression") {
        let object = callee.node("object").and_then(|object| object.name());
        let router = callee
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| name == "Router");
        return router && object.is_some_and(|object| express.iter().any(|name| *name == object));
    }
    callee
        .name()
        .is_some_and(|callee| express.iter().any(|name| *name == callee))
}

pub fn parses(argument: Node, parsers: &[String]) -> bool {
    let Some(callee) = argument.node("callee").filter(|_| argument.is("CallExpression")) else {
        return false;
    };
    if callee.is("MemberExpression") {
        let object = callee.node("object").and_then(|object| object.name());
        let method = callee.node("property").and_then(|property| property.name());
        return object.is_some_and(|object| parsers.iter().any(|name| *name == object))
            && method.is_some_and(|method| matches!(method.as_ref(), "json" | "urlencoded"));
    }
    callee
        .name()
        .is_some_and(|name| matches!(name.as_ref(), "json" | "urlencoded" | "bodyParser"))
}

fn step_of<'v>(call: Node<'v>, method: &str, parsers: &[String]) -> Step<'v> {
    let mut arguments: Vec<Node> = call.list("arguments").into_iter().flatten().collect();
    let pathed = arguments.first().is_some_and(|first| is_path(*first));
    if pathed {
        arguments.remove(0);
    }
    // `app.route()` has its handlers chained on it, so the call stands for them.
    if method == "route" {
        return Step::Route(call, vec![call]);
    }
    let parsing = arguments.iter().filter(|argument| parses(**argument, parsers)).count();
    if method == "use" && parsing > 0 && (pathed || parsing < arguments.len()) {
        return Step::Scoped;
    }
    let router = arguments
        .iter()
        .any(|argument| argument.name().is_some_and(|name| name.to_lowercase().contains("rout")));
    if method != "use" || pathed || router {
        Step::Route(call, arguments)
    } else if arguments.iter().any(|argument| parses(*argument, parsers)) {
        Step::Parser(call)
    } else {
        Step::Use(arguments)
    }
}

/// The block whose statements a call is one of, looking through `await` and an assignment of its result.
fn block_of(call: Node<'_>) -> Option<Node<'_>> {
    let mut at = call.parent()?;
    while matches!(
        at.kind(),
        "AwaitExpression" | "VariableDeclarator" | "VariableDeclaration"
    ) {
        at = at.parent()?;
    }
    let block = if at.is("ExpressionStatement") { at.parent()? } else { at };
    matches!(block.kind(), "Program" | "BlockStatement").then_some(block)
}

/// The app a call registers on or is handed, with the step it makes; `None` for the step when the order is not known.
fn registration<'v>(call: Node<'v>, app: &str, parsers: &[String]) -> Option<Step<'v>> {
    let callee = call.node("callee")?;
    let on_app = callee.is("MemberExpression")
        && !callee.flag("computed")
        && callee
            .node("object")
            .and_then(|object| object.name())
            .is_some_and(|name| name == app);
    if on_app {
        let method = callee
            .node("property")
            .filter(|property| property.is("Identifier"))?
            .name()?;
        let registers = METHODS.contains(&method.as_ref())
            && call.list("arguments").len() > usize::from(!matches!(method.as_ref(), "use" | "route"));
        return registers.then(|| step_of(call, &method, parsers));
    }
    let handed = call
        .list("arguments")
        .into_iter()
        .flatten()
        .any(|at| at.name().is_some_and(|name| name == app));
    let serves = callee
        .name()
        .is_some_and(|name| name == "createServer" || name == "request");
    (handed && !serves).then_some(Step::Passed(callee))
}

/// Whether every use of the name is one whose effect on the registrations is read.
fn only_followed(view: &View, name: &str) -> bool {
    let named = view
        .nodes()
        .filter(|node| node.is("Identifier") && node.name().is_some_and(|found| found == name));
    let mut declared = 0;
    let followed = named.into_iter().all(|node| {
        let Some(parent) = node.parent() else { return false };
        match parent.kind() {
            "VariableDeclarator" if parent.node("id") == Some(node) => {
                declared += 1;
                true
            }
            "MemberExpression" => true,
            "CallExpression" | "ReturnStatement" | "ExportDefaultDeclaration" | "ExportSpecifier" => true,
            "AssignmentExpression" => {
                let target = parent.node("left").filter(|left| left.is("MemberExpression"));
                let object = target
                    .and_then(|left| left.node("object"))
                    .and_then(|object| object.name());
                object.is_some_and(|object| object == "module" || object == "exports")
            }
            _ => false,
        }
    });
    followed && declared == 1
}

pub fn apps(view: &View) -> Vec<App<'_>> {
    let bindings = imported_bindings(view.program());
    let bound_to = |module: &str| -> Vec<String> {
        let from = bindings.iter().filter(|(_, binding)| binding.module == module);
        from.map(|(name, _)| name.clone()).collect()
    };
    let express = bound_to("express");
    if express.is_empty() {
        return Vec::new();
    }
    let mut parsers = express.clone();
    parsers.extend(bound_to("body-parser"));
    let calls: Vec<Node> = view.nodes().filter(|node| node.is("CallExpression")).collect();
    let mut found = Vec::new();
    for declarator in view.nodes().filter(|node| node.is("VariableDeclarator")) {
        let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else {
            continue;
        };
        let Some(name) = id.name() else { continue };
        let Some(init) = declarator.node("init").filter(|init| creates_app(*init, &express)) else {
            continue;
        };
        if !only_followed(view, &name) {
            continue;
        }
        let router = init.node("callee").is_some_and(|callee| {
            let property = callee.node("property").and_then(|property| property.name());
            property.or_else(|| callee.name()).is_some_and(|name| name == "Router")
        });
        let parser_elsewhere = calls
            .iter()
            .any(|call| parses(*call, &parsers) && !call.parent().is_some_and(|parent| parent.is("CallExpression")));
        let Some(home) = declarator.parent().and_then(|declaration| declaration.parent()) else {
            continue;
        };
        let home = if home.is("ExportNamedDeclaration") {
            home.parent()
        } else {
            Some(home)
        };
        let mut steps: Vec<(u32, Node, Step)> = calls
            .iter()
            .filter_map(|call| Some((call.start(), *call, registration(*call, &name, &parsers)?)))
            .collect();
        steps.sort_by_key(|(start, ..)| *start);
        // A function that registers from inside runs when called, which may be before or after anything here.
        // What a function handed the app registers under a condition is read for what it may parse or catch anyway.
        let ordered = steps
            .iter()
            .filter(|(.., step)| !matches!(step, Step::Passed(_)))
            .all(|(_, call, _)| {
                block_of(*call).is_some_and(|block| Some(block) == home || block.ancestors().any(|up| Some(up) == home))
                    && !call.ancestors().take_while(|up| Some(*up) != home).any(|up| {
                        up.kind().ends_with("Statement")
                            && !matches!(up.kind(), "ExpressionStatement" | "BlockStatement")
                            || up.kind().contains("Function")
                                && !up.parent().is_some_and(|by| by.node("callee") == Some(up))
                    })
            });
        if ordered {
            let steps = steps.into_iter().map(|(_, _, step)| step).collect();
            found.push(App {
                router,
                parser_elsewhere,
                steps,
            });
        }
    }
    found
}
