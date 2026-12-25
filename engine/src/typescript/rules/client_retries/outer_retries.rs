//! The retry around a call: the callback of `p-retry`, `async-retry` or `exponential-backoff`, or a counting loop
//! whose `catch` goes on to the next pass.
use super::File;
use super::built_clients::resolve_function;
use super::failures::failure_paths::{Answer, Reading};
use super::failures::loop_decisions::decides_outside;
use super::failures::plain_steps::runs_plain_calls;
use super::failures::read_names::is_defined_in;
use super::failures::service_failures::{Failure, OTHER_FAILURE, OVERLOADS, named_verdict};
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::retry_loops::{exits_loop, retrying_try};
use crate::typescript::rules::writes::syntax::{member_name, static_key, unwrapped};
use std::cell::Cell;
use std::rc::Rc;

/// Which failures an outer retry repeats: all of them, the rate limits and server errors alone, or neither.
#[derive(Clone, Copy, PartialEq)]
pub enum Failures {
    All,
    Overload,
    Other,
}

pub struct OuterRetry<'v> {
    pub label: String,
    pub failures: Failures,
    pub attempt: Node<'v>,
    pub whole: Node<'v>,
    pub params: Vec<Node<'v>>,
}

/// What one option does with a failure.
enum Choice<'v> {
    Everything,
    Filter(Node<'v>),
    Listener(Node<'v>),
}

struct Library {
    module: &'static str,
    name: &'static str,
    count: &'static str,
    single: f64,
    filters: &'static [&'static str],
}

const LIBRARIES: [Library; 3] = [
    Library {
        module: "p-retry",
        name: "default",
        count: "retries",
        single: 0.0,
        filters: &["shouldRetry", "shouldConsumeRetry"],
    },
    Library {
        module: "async-retry",
        name: "default",
        count: "retries",
        single: 0.0,
        filters: &[],
    },
    Library {
        module: "exponential-backoff",
        name: "backOff",
        count: "numOfAttempts",
        single: 1.0,
        filters: &["retry"],
    },
];
const ABORT: &str = "AbortError";
const MAX_CALLS: usize = 40;

fn library_of(file: &File, callee: Node) -> Option<&'static Library> {
    let binding = file.binding(callee)?;
    LIBRARIES
        .iter()
        .find(|library| library.module == binding.module && library.name == binding.name)
}

fn is_callback(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

fn reading<'r, 'c, 'a, 'v>(
    file: &'r File<'c, 'a, 'v>,
    failure: &'r Failure,
    source: Option<Node<'v>>,
    bail: Option<String>,
) -> Reading<'r, 'c, 'a, 'v> {
    Reading {
        file,
        failure,
        sources: source.into_iter().collect(),
        bail,
        steps: 0,
        budget: Rc::new(Cell::new(MAX_CALLS)),
    }
}

fn function_of<'v>(file: &File<'_, '_, 'v>, value: Node<'v>) -> Option<Node<'v>> {
    if is_callback(value) {
        Some(value)
    } else {
        resolve_function(file, value).filter(|found| is_function(*found))
    }
}

fn first_param(function: Node) -> Option<Node> {
    function.nodes("params").first().copied()
}

/// `None` when the option turns retrying off or hides the choice.
fn option_choice<'v>(file: &File<'_, '_, 'v>, library: &Library, property: Node<'v>) -> Option<Choice<'v>> {
    let key = static_key(property).filter(|_| property.is("Property"))?;
    let value = property.node("value")?;
    if library.filters.contains(&key.as_str()) {
        return Some(Choice::Filter(value));
    }
    if key == library.count {
        let count = resolve_constant(file.scopes, value);
        let once = count.is("Literal") && count.get("value") == Value::Number(library.single);
        return if once { None } else { Some(Choice::Everything) };
    }
    if key == "onFailedAttempt" {
        function_of(file, value).map(Choice::Listener)
    } else {
        Some(Choice::Everything)
    }
}

fn options_choices<'v>(
    file: &File<'_, '_, 'v>,
    library: &Library,
    options: Option<Node<'v>>,
) -> Option<Vec<Choice<'v>>> {
    let Some(options) = options.map(|options| resolve_constant(file.scopes, options)) else {
        return Some(Vec::new());
    };
    if !options.is("ObjectExpression") {
        return None;
    }
    options
        .nodes("properties")
        .into_iter()
        .map(|property| option_choice(file, library, property))
        .collect()
}

fn choice_repeats<'v>(file: &File<'_, '_, 'v>, choice: &Choice<'v>, failure: &Failure) -> bool {
    match choice {
        Choice::Everything => true,
        Choice::Filter(filter) => match function_of(file, *filter) {
            Some(chosen) => {
                let answer = reading(file, failure, first_param(chosen), None).function_answer(chosen);
                matches!(answer, Answer::Yes | Answer::Either)
            }
            None => named_verdict(*filter, failure) == Some(true),
        },
        Choice::Listener(heard) => {
            let Some(body) = heard.node("body") else { return false };
            if !body.is("BlockStatement") {
                return runs_plain_calls(file, body);
            }
            let paths = reading(file, failure, first_param(*heard), None).paths_of(&body.nodes("body"));
            paths.goes_on || paths.exits.iter().any(|exit| exit.is("ReturnStatement"))
        }
    }
}

fn chosen_failures(repeats: impl Fn(&Failure) -> bool) -> Failures {
    if !OVERLOADS.iter().any(&repeats) {
        Failures::Other
    } else if repeats(&OTHER_FAILURE) {
        Failures::All
    } else {
        Failures::Overload
    }
}

fn handlers_around<'v>(call: Node<'v>, whole: Node<'v>) -> Vec<Node<'v>> {
    let tries = call
        .ancestors()
        .filter(|node| whole.contains(*node) && node.is("TryStatement"));
    tries
        .filter(|node| node.node("block").is_some_and(|block| block.contains(call)))
        .filter_map(|node| node.node("handler"))
        .collect()
}

fn is_abort(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("NewExpression")).map(unwrapped) else {
        return false;
    };
    if callee.is("MemberExpression") {
        return member_name(callee).as_deref() == Some(ABORT);
    }
    callee.is("Identifier") && callee.name().as_deref() == Some(ABORT)
}

fn aborts(retried: Node, bail: Option<&str>) -> bool {
    let bails = |node: Node| {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("Identifier"));
        bail.is_some() && callee.and_then(|callee| callee.name()).as_deref() == bail
    };
    retried
        .node("body")
        .is_some_and(|body| body.descendants().into_iter().any(|node| is_abort(node) || bails(node)))
}

fn handler_body<'v>(handler: Node<'v>) -> Vec<Node<'v>> {
    handler.node("body").map(|body| body.nodes("body")).unwrap_or_default()
}

/// Whether a `throw` hands on the failure itself, or a new error that is plainly not an abort.
fn is_same_failure<'v>(file: &File<'_, '_, 'v>, handler: Node<'v>, thrown: Node<'v>) -> bool {
    let node = unwrapped(thrown);
    if node.is("NewExpression") {
        return !is_abort(node)
            && node
                .node("callee")
                .is_some_and(|callee| file.text(callee).ends_with("Error"));
    }
    handler
        .node("param")
        .is_some_and(|param| is_defined_in(file, node, param))
}

fn passes_on<'v>(file: &File<'_, '_, 'v>, handler: Node<'v>, failure: &Failure, bail: Option<&str>) -> bool {
    let reading = reading(file, failure, handler.node("param"), bail.map(str::to_string));
    let thrown = |exit: &Node<'v>| {
        let argument = exit.node("argument").filter(|_| exit.is("ThrowStatement"));
        argument.is_some_and(|argument| is_same_failure(file, handler, argument))
    };
    reading.paths_of(&handler_body(handler)).exits.iter().any(thrown)
}

fn wrapper_retry<'v>(file: &File<'_, '_, 'v>, request: Node<'v>, retried: Node<'v>) -> Option<OuterRetry<'v>> {
    let wrapper = retried.parent().filter(|wrapper| wrapper.is("CallExpression"))?;
    let arguments = wrapper.nodes("arguments");
    let callee = wrapper.node("callee").filter(|_| arguments.first() == Some(&retried))?;
    let choices = options_choices(file, library_of(file, callee)?, arguments.get(1).copied())?;
    let params = retried.nodes("params");
    let bail = params
        .first()
        .filter(|bail| bail.is("Identifier"))
        .and_then(|bail| bail.name());
    let handlers = handlers_around(request, retried);
    if handlers.is_empty() && aborts(retried, bail.as_deref()) {
        return None;
    }
    let failures = chosen_failures(|failure| {
        handlers
            .iter()
            .all(|handler| passes_on(file, *handler, failure, bail.as_deref()))
            && choices.iter().all(|choice| choice_repeats(file, choice, failure))
    });
    let label = format!("`{}`", file.text(callee));
    Some(OuterRetry {
        label,
        failures,
        attempt: retried.node("body")?,
        whole: wrapper,
        params,
    })
}

fn goes_round<'v>(file: &File<'_, '_, 'v>, handler: Node<'v>, failure: &Failure) -> bool {
    let paths = reading(file, failure, handler.node("param"), None).paths_of(&handler_body(handler));
    paths.goes_on || paths.exits.iter().any(|exit| exit.is("ContinueStatement"))
}

fn loop_retry<'v>(file: &File<'_, '_, 'v>, request: Node<'v>, lp: Node<'v>) -> Option<OuterRetry<'v>> {
    let attempt = retrying_try(lp, request)?;
    let (handler, block) = (attempt.node("handler")?, attempt.node("block")?);
    if !exits_loop(block) || decides_outside(file, handler, lp) {
        return None;
    }
    let inner = handlers_around(request, block);
    let failures = chosen_failures(|failure| {
        inner.iter().all(|each| passes_on(file, *each, failure, None)) && goes_round(file, handler, failure)
    });
    Some(OuterRetry {
        label: "this retry loop".to_string(),
        failures,
        attempt: block,
        whole: lp,
        params: Vec::new(),
    })
}

pub fn outer_retry<'v>(file: &File<'_, '_, 'v>, request: Node<'v>) -> Option<OuterRetry<'v>> {
    for node in request.ancestors() {
        if is_function(node) {
            return if is_callback(node) {
                wrapper_retry(file, request, node)
            } else {
                None
            };
        }
        match node.kind() {
            "ForOfStatement" | "ForInStatement" => return None,
            "ForStatement" | "WhileStatement" | "DoWhileStatement" => return loop_retry(file, request, node),
            _ => {}
        }
    }
    None
}
