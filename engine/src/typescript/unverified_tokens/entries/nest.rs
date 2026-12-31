//! NestJS: the handlers of controllers, resolvers and gateways, and the guards and interceptors around them.
use super::nest_gates::{application, guard_text, is_unmarked, skips_open, skips_unmarked, used};
use super::{Chain, Runs, Sources, Step, Takes, names_signing_in};
use crate::typescript::value_flow::{Project, decorator_name, key_name};
use oxc_ast::AstKind;
use oxc_ast::ast::{Class, ClassElement, Decorator, MethodDefinition};

pub const HANDLING: [&str; 11] = [
    "Get",
    "Post",
    "Put",
    "Patch",
    "Delete",
    "All",
    "Head",
    "Options",
    "Query",
    "Mutation",
    "SubscribeMessage",
];
pub const CONTROLLERS: [&str; 3] = ["Controller", "Resolver", "WebSocketGateway"];
const OPEN: [&str; 4] = ["Public", "SkipAuth", "AllowAnonymous", "NoAuth"];

fn handles(method: &MethodDefinition) -> bool {
    let decorated = method
        .decorators
        .iter()
        .any(|one| decorator_name(&one.expression).is_some_and(|name| HANDLING.contains(&name)));
    decorated || key_name(&method.key).as_deref() == Some("handleConnection")
}

fn is_open(decorators: &[Decorator]) -> bool {
    decorators
        .iter()
        .any(|one| decorator_name(&one.expression).is_some_and(|name| OPEN.contains(&name)))
}

/// A decorator of the project or of a package that signs callers in, which is not read.
fn signs_in(decorators: &[Decorator]) -> bool {
    decorators.iter().any(|one| {
        decorator_name(&one.expression).is_some_and(|name| {
            let lowered = name.to_lowercase();
            name != "UseGuards"
                && ["auth", "protected", "secure"]
                    .iter()
                    .any(|word| lowered.contains(word))
                && names_signing_in(name)
        })
    })
}

/// The guards and interceptors of the application, and whether each lets an open handler pass.
struct Application<'a> {
    gates: Vec<Step<'a>>,
    skips: Vec<bool>,
}

struct Controller<'a> {
    module: usize,
    class: &'a Class<'a>,
}

fn controllers<'a>(sources: &Sources<'a>) -> Vec<Controller<'a>> {
    let mut controllers = Vec::new();
    for (module, source, _) in sources {
        let classes = source.semantic.nodes().iter().filter_map(|node| match node.kind() {
            AstKind::Class(class) => Some(class),
            _ => None,
        });
        let decorated = classes.filter(|class| is_controller(&class.decorators));
        controllers.extend(decorated.map(|class| Controller { module: *module, class }));
    }
    controllers
}

fn is_controller(decorators: &[Decorator]) -> bool {
    decorators
        .iter()
        .any(|one| decorator_name(&one.expression).is_some_and(|name| CONTROLLERS.contains(&name)))
}

impl<'a> Controller<'a> {
    /// What runs before a handler, apart from what lets it pass because it says it is open or asks no role.
    fn gates(
        &self,
        project: &mut Project<'a>,
        method: &'a MethodDefinition<'a>,
        everywhere: &Application<'a>,
    ) -> Vec<Step<'a>> {
        let class = &self.class.decorators;
        let open = is_open(&method.decorators) || is_open(class);
        let global = everywhere.gates.iter().zip(&everywhere.skips);
        let global = global.filter(|(_, skips)| !(open && **skips));
        let mut gates: Vec<Step<'a>> = global.map(|(gate, _)| *gate).collect();
        gates.extend(used(self.module, class));
        gates.extend(used(self.module, &method.decorators));
        if open {
            gates.retain(|gate| !skips_open(project, gate));
        }
        if is_unmarked(&method.decorators) && is_unmarked(class) {
            gates.retain(|gate| !guard_text(project, gate).is_some_and(skips_unmarked));
        }
        gates
    }

    fn chain(
        &self,
        project: &mut Project<'a>,
        element: &'a ClassElement<'a>,
        everywhere: &Application<'a>,
    ) -> Option<Chain<'a>> {
        let ClassElement::MethodDefinition(method) = element else {
            return None;
        };
        if !handles(method) {
            return None;
        }
        let name = method.key.static_name()?;
        let written = method.key.name_in(project.modules[self.module].text);
        let mut chain = Chain::of(Step {
            module: self.module,
            runs: Runs::Method(self.class, written),
            takes: Takes::Decorated,
        });
        if name.as_str() != Some("handleConnection") {
            chain.gates = self.gates(project, method, everywhere);
        }
        chain.unreadable = signs_in(&self.class.decorators) || signs_in(&method.decorators);
        Some(chain)
    }
}

pub fn chains<'a>(project: &mut Project<'a>, sources: &Sources<'a>) -> Vec<Chain<'a>> {
    let controllers = controllers(sources);
    if controllers.is_empty() {
        return Vec::new();
    }
    let gates = application(sources);
    let skips = gates.iter().map(|gate| skips_open(project, gate)).collect();
    let everywhere = Application { gates, skips };
    let mut chains = Vec::new();
    for controller in controllers {
        let elements = &controller.class.body.body;
        chains.extend(
            elements
                .iter()
                .filter_map(|element| controller.chain(project, element, &everywhere)),
        );
    }
    chains
}

trait Named<'a> {
    fn name_in(&self, text: &'a str) -> Option<&'a str>;
}

impl<'a> Named<'a> for oxc_ast::ast::PropertyKey<'_> {
    fn name_in(&self, text: &'a str) -> Option<&'a str> {
        use oxc_span::GetSpan;
        let span = self.span();
        Some(&text[span.start as usize..span.end as usize])
    }
}
