//! `fake-timers-require-restore`: fake timers, stubs, and writes to `process.env` or globals that a test file makes
//! and nothing restores for the tests that follow.
mod direct_writes;
mod restore_hook;
mod timers;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_runtime::runner_apis::{Apis, fake_timer_change, member_name};
use crate::typescript::rules::testing_library::nodes::string_literal;
use direct_writes::WriteTracker;
use restore_hook::restore_hook_fix;
use std::collections::HashSet;
use timers::restored_clock;

const RULE: &str = "fake-timers-require-restore";
const RESTORING_HOOKS: [&str; 4] = ["afterEach", "afterAll", "after", "onTestFinished"];
const RESTORE_CALL_HOOKS: [&str; 5] = ["afterEach", "afterAll", "after", "onTestFinished", "beforeEach"];
const FILE_ISOLATED_CLOCKS: [&str; 2] = ["vitest", "jest"];
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
const USER_EVENT_PACKAGE: &str = "@testing-library/user-event";
const NODE_TEST_MODULE: &str = "node:test";
const UNRESTORED: &str = "Fake timers stay on for the tests that follow. Restore them: {{restore}}.";
const UNRESTORED_WITH_USER_EVENT: &str = "Fake timers stay on for the tests that follow. Restore them: {{restore}}. With user-event, create the user with `userEvent.setup({ advanceTimers: {{advance}} })` or its clicks wait forever.";
const UNRESTORED_GLOBAL: &str = "This stubbed global stays stubbed for the tests that follow. Restore it: `afterEach(() => { vi.unstubAllGlobals(); });`, or stub it once in a setup file.";
const UNRESTORED_ENV: &str = "This stubbed environment variable stays set for the tests that follow. Restore it: `afterEach(() => { vi.unstubAllEnvs(); });`.";

struct Tracked<'v> {
    node: Node<'v>,
    restored_by: String,
    kind: Option<&'static str>,
    stub: Option<String>,
}

fn clock_restore(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        "vitest" => Some(("`afterEach(() => { vi.useRealTimers(); });`", "vi.advanceTimersByTime")),
        "jest" => Some((
            "`afterEach(() => { jest.useRealTimers(); });`",
            "jest.advanceTimersByTime",
        )),
        "node" => Some((
            "`afterEach(() => { mock.timers.reset(); });`, or enable them on the test context (`t.mock.timers.enable()`), which resets when the test ends",
            "(ms) => mock.timers.tick(ms)",
        )),
        "sinon" => Some((
            "`afterEach(() => { clock.restore(); });` (`clock.uninstall()` for a clock from `@sinonjs/fake-timers`)",
            "(ms) => clock.tick(ms)",
        )),
        _ => None,
    }
}

fn stub_restore(stub: &str) -> Option<&'static str> {
    match stub {
        "stubGlobal" => Some("unstubAllGlobals"),
        "stubEnv" => Some("unstubAllEnvs"),
        _ => None,
    }
}

fn is_restoring_hook(node: Node) -> bool {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("Identifier"));
    callee
        .and_then(|callee| callee.name())
        .is_some_and(|name| RESTORING_HOOKS.contains(&name.as_ref()))
}

/// `isRestoreCallHook`: a hook, named alone or as a member (`t.after`, `test.beforeEach`), whose restore calls clean up
/// before the next test runs; `beforeEach` counts, since it runs before each test that follows.
fn is_restore_call_hook(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    let name = if callee.is("Identifier") {
        callee.name()
    } else if callee.is("MemberExpression") && !callee.flag("computed") {
        callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name())
    } else {
        None
    };
    name.is_some_and(|name| RESTORE_CALL_HOOKS.contains(&name.as_ref()))
}

fn is_module_level(node: Node) -> bool {
    !node.ancestors().any(|ancestor| FUNCTIONS.contains(&ancestor.kind()))
}

fn is_root_hook_method(node: Node) -> bool {
    let key = node
        .node("key")
        .filter(|key| node.is("Property") && key.is("Identifier"));
    key.and_then(|key| key.name())
        .is_some_and(|name| RESTORING_HOOKS.contains(&name.as_ref()))
        && node.parent().is_some_and(|parent| parent.is("ObjectExpression"))
}

/// `isRestoredByHookOrFinally`.
pub fn is_restored_by_hook_or_finally(call: Node) -> bool {
    call.ancestors().any(|ancestor| {
        is_restoring_hook(ancestor)
            || is_root_hook_method(ancestor)
            || (ancestor.is("TryStatement")
                && ancestor
                    .node("finalizer")
                    .is_some_and(|finalizer| finalizer.start() <= call.start()))
    })
}

fn vitest_member<'a>(apis: &Apis, node: Option<Node<'a>>) -> Option<String> {
    let node = node.filter(|node| node.is("MemberExpression"))?;
    let vitest = node.node("object").and_then(|object| apis.kind_of_object(object)) == Some("vitest");
    vitest.then(|| member_name(node)).flatten()
}

fn is_test_context_clock(call: Node, test_modules: &HashSet<String>) -> bool {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
    let timers = callee
        .and_then(|callee| callee.node("object"))
        .filter(|timers| timers.is("MemberExpression"));
    let Some(mock) = timers
        .and_then(|timers| timers.node("object"))
        .filter(|mock| mock.is("MemberExpression"))
    else {
        return false;
    };
    let module = mock
        .node("object")
        .filter(|object| object.is("Identifier"))
        .and_then(|object| object.name());
    !module.is_some_and(|name| test_modules.contains(name.as_ref()))
}

fn restore_of(apis: &Apis, callee: Node) -> Vec<String> {
    let clock = restored_clock(apis, callee).map(|kind| format!("clock:{kind}"));
    clock
        .into_iter()
        .chain(vitest_member(apis, Some(callee)))
        .filter(|restore| !restore.is_empty())
        .collect()
}

fn restores_in(apis: &Apis, node: Node) -> Vec<String> {
    if is_restore_call_hook(node) {
        return node
            .nodes("arguments")
            .into_iter()
            .flat_map(|argument| restore_of(apis, argument))
            .collect();
    }
    let restore_call = is_restored_by_hook_or_finally(node) || node.ancestors().any(is_restore_call_hook);
    match node.node("callee") {
        Some(callee) if restore_call => restore_of(apis, callee),
        _ => Vec::new(),
    }
}

fn tracked_call<'v>(
    apis: &Apis,
    node: Node<'v>,
    checked_stubs: &HashSet<&str>,
    test_modules: &HashSet<String>,
) -> Option<Tracked<'v>> {
    if let Some(change) = fake_timer_change(apis, node).filter(|change| change.fake) {
        if !is_test_context_clock(node, test_modules) {
            if FILE_ISOLATED_CLOCKS.contains(&change.kind) && is_module_level(node) {
                return None;
            }
            return Some(Tracked {
                node,
                kind: Some(change.kind),
                restored_by: format!("clock:{}", change.kind),
                stub: None,
            });
        }
    }
    let stub = vitest_member(apis, node.node("callee")).filter(|stub| checked_stubs.contains(stub.as_str()))?;
    let restored_by = stub_restore(&stub)?.to_string();
    Some(Tracked {
        node,
        kind: None,
        restored_by,
        stub: Some(stub),
    })
}

fn message_of(tracked: &Tracked, uses_user_event: bool) -> String {
    match tracked.stub.as_deref() {
        Some("stubEnv") => return UNRESTORED_ENV.to_string(),
        Some(_) => return UNRESTORED_GLOBAL.to_string(),
        None => {}
    }
    let template = if uses_user_event {
        UNRESTORED_WITH_USER_EVENT
    } else {
        UNRESTORED
    };
    match tracked.kind.and_then(clock_restore) {
        Some((restore, advance)) => template.replace("{{restore}}", restore).replace("{{advance}}", advance),
        None => template.to_string(),
    }
}

fn fixed_method(tracked: &Tracked) -> Option<String> {
    let callee = tracked
        .node
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))?;
    if tracked.stub.is_some() {
        return tracked.stub.clone();
    }
    (tracked.kind == Some("vitest")).then(|| member_name(callee)).flatten()
}

fn report_unrestored(context: &mut Context, scopes: &Scopes, unrestored: &[Tracked], uses_user_event: bool) {
    let mut planned: HashSet<String> = HashSet::new();
    for tracked in unrestored {
        let method = fixed_method(tracked).filter(|method| !planned.contains(method));
        let plan = method
            .as_ref()
            .and_then(|method| restore_hook_fix(context, scopes, tracked.node, method));
        if let (Some(method), Some(_)) = (method, &plan) {
            planned.insert(method);
        }
        let fixes = Fixes::fix(plan.into_iter().collect());
        let range = (tracked.node.start(), Some(tracked.node.end()));
        context.report_fixing(RULE, range, message_of(tracked, uses_user_event), &fixes);
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let enabled = |option: &str| context.setting(&format!("{RULE}.{option}")) == Some("true");
    let checked_stubs: HashSet<&str> = [(enabled("globals"), "stubGlobal"), (enabled("envs"), "stubEnv")]
        .into_iter()
        .filter_map(|(on, stub)| on.then_some(stub))
        .collect();
    let mut apis = Apis::new();
    let mut tracker = WriteTracker::new(scopes);
    let mut calls: Vec<Tracked> = Vec::new();
    let mut restored: HashSet<String> = HashSet::new();
    let mut test_modules: HashSet<String> = HashSet::new();
    let mut uses_user_event = false;
    for node in view.nodes() {
        apis.observe(node);
        match node.kind() {
            "ImportDeclaration" => {
                let source = string_literal(node.node("source"));
                uses_user_event |= source.as_deref() == Some(USER_EVENT_PACKAGE);
                if source.as_deref() == Some(NODE_TEST_MODULE) {
                    for specifier in node.nodes("specifiers") {
                        test_modules.extend(
                            specifier
                                .node("local")
                                .and_then(|local| local.name())
                                .map(|name| name.into_owned()),
                        );
                    }
                }
            }
            "AssignmentExpression" | "UnaryExpression" => tracker.record(node),
            "CallExpression" => {
                tracker.call(node);
                calls.extend(tracked_call(&apis, node, &checked_stubs, &test_modules));
                restored.extend(restores_in(&apis, node));
            }
            _ => {}
        }
    }
    let unrestored: Vec<Tracked> = calls
        .into_iter()
        .filter(|call| !restored.contains(&call.restored_by))
        .collect();
    report_unrestored(context, scopes, &unrestored, uses_user_event);
    for (node, message) in tracker.unrestored() {
        context.report_range(RULE, node.start(), Some(node.end()), message.to_string());
    }
}
