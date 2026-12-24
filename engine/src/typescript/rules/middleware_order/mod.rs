//! `no-misplaced-middleware`: Express runs handlers in the order they are registered, so a body parser added after a
//! route that reads `req.body`, an error handler added before every route, and an error handler with three parameters
//! never do their work.
mod reached;
mod registrations;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use reached::Sources;
use registrations::{App, Step, apps};

const RULE: &str = "no-misplaced-middleware";
const THREE_PARAMETERS: &str = "Express tells an error handler apart by its four parameters. With three it is ordinary \
    middleware: errors skip it, and the first parameter receives the request. Add `next` as the fourth.";
const EARLY_HANDLER: &str = "This error handler is registered before the routes, so errors from the routes after it \
    never reach it and Express answers them itself. Register it after the routes.";

fn late_parser(line: usize) -> String {
    format!(
        "Express runs handlers in registration order: what is registered on line {line} reads `req.body` before this \
         parser has run, so it sees `undefined`. Register the parser first."
    )
}

fn late<'v>(app: &App<'v>, sources: &Sources<'v, '_>) -> Vec<(Node<'v>, usize)> {
    let mut found = Vec::new();
    for (at, step) in app.steps.iter().enumerate() {
        let Step::Parser(call) = step else { continue };
        if app.router || app.parser_elsewhere {
            break;
        }
        let before = &app.steps[..at];
        let unsure = before.iter().any(|earlier| match earlier {
            Step::Parser(_) | Step::Scoped => true,
            Step::Passed(register) => !sources.cannot_parse(*register),
            Step::Use(arguments) => !arguments.iter().all(|argument| sources.cannot_parse(*argument)),
            Step::Route(..) => false,
        });
        if unsure || sources.reads_the_stream() {
            continue;
        }
        let reader = before.iter().find_map(|earlier| match earlier {
            Step::Route(route, arguments) if sources.reads_unparsed_body(arguments) => Some(*route),
            Step::Passed(register) if sources.reads_unparsed_body(&[*register]) => Some(*register),
            _ => None,
        });
        if let Some(reader) = reader {
            found.push((*call, reader.start() as usize));
        }
    }
    found
}

fn early_handlers<'v>(app: &App<'v>, sources: &Sources<'v, '_>) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    for (at, step) in app.steps.iter().enumerate() {
        let Step::Use(arguments) = step else { continue };
        let Some(handler) = arguments
            .iter()
            .find(|argument| sources.parameters(**argument).len() == 4)
        else {
            continue;
        };
        let (before, after) = app.steps.split_at(at);
        let routed = before.iter().any(|earlier| match earlier {
            Step::Route(_, handlers) => !sources.cannot_fail(handlers),
            Step::Use(arguments) => arguments.iter().any(|argument| sources.mounts_routes(*argument)),
            Step::Passed(_) => true,
            _ => false,
        });
        let selective = !sources.catches_everything(*handler);
        let later = after[1..]
            .iter()
            .any(|next| matches!(next, Step::Route(..) | Step::Passed(_)));
        let caught = after[1..].iter().any(|next| match next {
            Step::Use(arguments) => !arguments.iter().all(|argument| sources.cannot_catch(*argument)),
            Step::Passed(argument) => !sources.cannot_catch(*argument),
            _ => false,
        });
        // A handler right after what can fail is that middleware's own.
        let own = match before.last() {
            Some(Step::Parser(_) | Step::Scoped) => true,
            Some(Step::Use(arguments)) => !arguments.iter().all(|argument| sources.passes_no_error(*argument)),
            _ => false,
        };
        if !routed && !selective && !own && later && !caught {
            found.push(*handler);
        }
    }
    found
}

fn three_parameters<'v>(app: &App<'v>, sources: &Sources<'v, '_>) -> Vec<Node<'v>> {
    let named = |names: &[String]| {
        let [error, request, response] = names else {
            return false;
        };
        matches!(error.as_str(), "err" | "error")
            && matches!(request.trim_start_matches('_'), "req" | "request")
            && matches!(response.trim_start_matches('_'), "res" | "response")
    };
    let used = app.steps.iter().filter_map(|step| match step {
        Step::Use(arguments) => Some(arguments),
        _ => None,
    });
    used.flatten()
        .copied()
        .filter(|argument| named(&sources.parameters(*argument)))
        .collect()
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let apps = apps(view);
    if apps.is_empty() {
        return;
    }
    let sources = Sources::new(view, scopes, context.file);
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for app in &apps {
        for (parser, reader) in late(app, &sources) {
            let line = context.file.text[..reader.min(context.file.text.len())]
                .matches('\n')
                .count()
                + 1;
            found.push((parser.start(), parser.end(), late_parser(line)));
        }
        found.extend(
            early_handlers(app, &sources)
                .iter()
                .map(|at| (at.start(), at.end(), EARLY_HANDLER.to_string())),
        );
        found.extend(
            three_parameters(app, &sources)
                .iter()
                .map(|at| (at.start(), at.end(), THREE_PARAMETERS.into())),
        );
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
