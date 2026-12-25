//! `no-unused-dom-environment`: a test file that runs in a DOM environment (`jsdom`, `happy-dom`) without using the
//! DOM. The environment comes from an `@vitest-environment` or `@jest-environment` directive, from an import that
//! registers a global DOM, or from the project default. The file's own text is scanned here; the modules it imports
//! and the project's setup files are read by the caller, which answers the `closure-without-dom` and
//! `setup-without-dom` questions each finding carries.
mod declared;
mod evidence;
mod messages;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::test_runtime::production_runtime::first_token;

const RULE: &str = "no-unused-dom-environment";
const CLOSURE: &str = "closure-without-dom";
const SETUP: &str = "setup-without-dom";

fn setting<'c>(context: &'c Context, key: &str) -> Option<&'c str> {
    context.setting(&format!("{RULE}.{key}"))
}

pub fn is_dom_environment(name: &str) -> bool {
    matches!(name, "jsdom" | "happy-dom")
}

fn closure_question(specifiers: &[String], aliases: &str) -> String {
    let listed = serde_json::to_string(specifiers).unwrap_or_default();
    format!("{{\"specifiers\":{listed},\"aliases\":{aliases}}}")
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if setting(context, "runnable") != Some("true") {
        return;
    }
    let runner = setting(context, "runner").unwrap_or("").to_string();
    let project = setting(context, "environment").unwrap_or("").to_string();
    let found = declared::declared_environment(context, view, &runner);
    let environment = found
        .as_ref()
        .map_or(project.as_str(), |declared| declared.name.as_str());
    if !is_dom_environment(environment) {
        return;
    }
    let scanned = evidence::scan(view, context.file.text);
    if scanned.uses_dom || scanned.opaque {
        return;
    }
    let aliases = setting(context, "aliases").unwrap_or("[]");
    let mut conditions = vec![(CLOSURE.to_string(), closure_question(&scanned.specifiers, aliases))];
    if let Some(setup) = setting(context, "setup").filter(|setup| !setup.is_empty()) {
        conditions.push((SETUP.to_string(), setup.to_string()));
    }
    let global_dom = setting(context, "global-dom");
    let message = messages::report(
        found.as_ref(),
        &messages::Project {
            environment: &project,
            global_dom,
            runner: &runner,
        },
    );
    let program = view.program();
    let (start, end) = found
        .as_ref()
        .and_then(|declared| declared.span)
        .unwrap_or((first_token(context.file.text) as u32, program.end()));
    let fix = found
        .as_ref()
        .and_then(|declared| declared.span.zip(declared.name_range))
        .map(|(_, (from, to))| Edit::replace(from, to, "node"));
    let fixes = Fixes::fix(fix.into_iter().collect());
    context.report_fixing_when(RULE, (start, Some(end)), message, conditions, &fixes);
}
