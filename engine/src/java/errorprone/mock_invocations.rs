//! DirectInvocationOnMock: methods called on a mock outside of `when` and `verify`.
use super::Context;
use super::annotation_args::annotation_value;
use super::call_match::static_on_class;
use super::fixes::Fix;
use super::locale_fix::qualify_static_import;
use super::lookup::field_of;
use super::odd_calls::receiver_class;
use super::positions::{arguments, preferred};
use super::symbol_key::{Key, declaration_key, expression_key};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent};
use crate::java::errorprone::parts::name_text;
use crate::java::helpers::declarators;
use crate::java::javac::locals::{Found, Scopes, declaration};
use crate::java::types::model::Type;
use std::cell::OnceCell;
use tree_sitter::Node;

const NAME: &str = "DirectInvocationOnMock";
const MOCKITO: &str = "org.mockito.Mockito";
const MOCK: &str = "org.mockito.Mock";

type Symbol = (String, String, Vec<Type>);

fn is_mock_call(context: &Context, node: Node) -> bool {
    if node.kind() != "method_invocation" || !static_on_class(context, node, MOCKITO, &["mock"]) {
        return false;
    }
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return false;
    };
    let parameters = resolved.method.parameters.clone();
    parameters == [Type::class("java.lang.Class")]
        || parameters == [Type::Array(Box::new(Type::class("java.lang.Object")))]
}

fn symbol_of(context: &Context, call: Node) -> Option<Symbol> {
    let resolved = context.resolver.resolve_call(call)?;
    Some((
        resolved.declaring,
        resolved.method.name.clone(),
        resolved.method.parameters.clone(),
    ))
}

/// A value that makes a variable real: anything but a `mock(...)` call, cast or parenthesized, or `null` (a tear-down
/// clears a mock with it).
fn real_value(context: &Context, value: Node) -> bool {
    let mut value = value;
    while matches!(value.kind(), "parenthesized_expression" | "cast_expression") {
        let Some(inner) = value.child_by_field_name("value").or_else(|| value.named_child(0)) else {
            break;
        };
        value = inner;
    }
    !is_mock_call(context, value) && value.kind() != "null_literal"
}

/// Whether `node` sits in a method that runs before each test (`@BeforeEach`, `@Before`, `setUp`): a mock assigned
/// there replaces whatever the field's initializer made.
fn in_set_up(context: &Context, node: Node) -> bool {
    let mut at = parent(node);
    while let Some(place) = at {
        if place.kind() == "method_declaration" {
            let named = place
                .child_by_field_name("name")
                .map_or_default(|name| context.text(name));
            let annotated = children(place)
                .into_iter()
                .filter(|part| part.kind() == "modifiers")
                .flat_map(children)
                .any(|annotation| {
                    annotation.child_by_field_name("name").is_some_and(|name| {
                        matches!(
                            context.text(name).rsplit('.').next(),
                            Some("Before" | "BeforeEach" | "BeforeAll" | "BeforeClass" | "BeforeMethod")
                        )
                    })
                });
            return annotated || named.eq_ignore_ascii_case("setUp");
        }
        at = parent(place);
    }
    false
}

/// The variables `mock(...)` is assigned to, less the fields that some other place assigns a real object: a check that
/// does not follow the flow cannot tell which of the two a call sees. A field initializer does not count against a
/// mock that a set-up method assigns, since the set-up always runs first.
fn find_mocks(context: &Context) -> Vec<Key> {
    let mut mocks = Vec::new();
    let mut real = Vec::new();
    let mut initialized = Vec::new();
    let mut set_up = Vec::new();
    crate::engine::source::walk(context.file.tree.root_node(), |node| match node.tag() {
        "local_variable_declaration" | "field_declaration" => {
            for declarator in declarators(node) {
                let Some(value) = declarator.child_by_field_name("value") else {
                    continue;
                };
                if is_mock_call(context, value) {
                    mocks.extend(declaration_key(context, declarator));
                } else if node.kind() == "field_declaration" && real_value(context, value) {
                    initialized.extend(declaration_key(context, declarator));
                }
            }
        }
        "assignment_expression" => {
            let Some(value) = node.child_by_field_name("right") else {
                return;
            };
            let key = node
                .child_by_field_name("left")
                .and_then(|target| expression_key(context, target));
            if is_mock_call(context, value) {
                if in_set_up(context, node) {
                    set_up.extend(
                        node.child_by_field_name("left")
                            .and_then(|target| expression_key(context, target)),
                    );
                }
                mocks.extend(key);
            } else if real_value(context, value) {
                real.extend(key.filter(|key| matches!(key, Key::Field(..))));
            }
        }
        _ => {}
    });
    real.extend(initialized.into_iter().filter(|key| !set_up.contains(key)));
    mocks.retain(|key| !real.contains(key));
    mocks
}

fn is_when(context: &Context, node: Node) -> bool {
    node.kind() == "method_invocation"
        && matches!(name_text(context, node), "when" | "given")
        && context.resolver.resolve_call(node).is_some()
}

fn on_descendant(context: &Context, call: Node, owner: &str, name: &str) -> bool {
    name_text(context, call) == name
        && context
            .resolver
            .resolve_call(call)
            .is_some_and(|resolved| !resolved.method.is_static)
        && receiver_class(context, call).is_some_and(|class| context.resolver.index.is_subtype(&class, owner))
}

fn is_then_call_real_method(context: &Context, call: Node) -> bool {
    on_descendant(
        context,
        call,
        "org.mockito.stubbing.OngoingStubbing",
        "thenCallRealMethod",
    ) || on_descendant(
        context,
        call,
        "org.mockito.BDDMockito.BDDMyOngoingStubbing",
        "willCallRealMethod",
    )
}

fn is_do_call_real_method(context: &Context, call: Node) -> bool {
    let receiver_is = |owner: &str, name: &str| {
        call.child_by_field_name("object").is_some_and(|object| {
            object.kind() == "method_invocation" && static_on_class(context, object, owner, &[name])
        })
    };
    (on_descendant(context, call, "org.mockito.stubbing.Stubber", "when") && receiver_is(MOCKITO, "doCallRealMethod"))
        || (on_descendant(context, call, "org.mockito.BDDMockito.BDDStubber", "given")
            && receiver_is("org.mockito.BDDMockito", "willCallRealMethod"))
}

/// `thenAnswer`, `then`, `doAnswer`, `willAnswer`, `will`, or `AdditionalAnswers.answer`/`answerVoid`:
/// a stubbing helper whose lambda or anonymous class runs when the stub is called, not when it is set up.
fn is_answer_stubbing(context: &Context, call: Node) -> bool {
    on_descendant(context, call, "org.mockito.stubbing.OngoingStubbing", "thenAnswer")
        || on_descendant(context, call, "org.mockito.stubbing.OngoingStubbing", "then")
        || static_on_class(context, call, MOCKITO, &["doAnswer"])
        || on_descendant(context, call, "org.mockito.stubbing.Stubber", "doAnswer")
        || on_descendant(context, call, "org.mockito.stubbing.LenientStubber", "doAnswer")
        || static_on_class(context, call, "org.mockito.BDDMockito", &["willAnswer", "will"])
        || on_descendant(context, call, "org.mockito.BDDMockito.BDDStubber", "will")
        || on_descendant(context, call, "org.mockito.BDDMockito.BDDStubber", "willAnswer")
        || on_descendant(
            context,
            call,
            "org.mockito.BDDMockito.BDDMyOngoingStubbing",
            "willAnswer",
        )
        || on_descendant(context, call, "org.mockito.BDDMockito.BDDMyOngoingStubbing", "will")
        || static_on_class(
            context,
            call,
            "org.mockito.AdditionalAnswers",
            &["answer", "answerVoid"],
        )
}

/// A lambda or anonymous-class body passed as an argument to an Answer stubbing call. Checking `class_body` rather
/// than the enclosing `object_creation_expression` keeps constructor arguments of the anonymous class checked.
fn is_answer_body(context: &Context, node: Node) -> bool {
    let mut expr = match node.kind() {
        "lambda_expression" => node,
        "class_body" => {
            let Some(creation) = parent(node).filter(|up| up.kind() == "object_creation_expression") else {
                return false;
            };
            creation
        }
        _ => return false,
    };
    while let Some(up) = parent(expr).filter(|up| matches!(up.kind(), "parenthesized_expression" | "cast_expression")) {
        expr = up;
    }
    let Some(list) = parent(expr).filter(|up| up.kind() == "argument_list") else {
        return false;
    };
    let Some(call) = parent(list).filter(|up| up.kind() == "method_invocation") else {
        return false;
    };
    is_answer_stubbing(context, call)
}

/// The parent javac sees: casts are skipped, the qualifier of a call has its method select as parent.
fn javac_parent(node: Node<'_>) -> Option<Node<'_>> {
    let mut current = node;
    loop {
        let up = parent(current)?;
        if up.kind() == "method_invocation" && up.child_by_field_name("object") == Some(current) {
            return None;
        }
        let up = if up.kind() == "argument_list" { parent(up)? } else { up };
        if up.kind() == "cast_expression" {
            current = up;
            continue;
        }
        return Some(up);
    }
}

/// `@Mock` without an explicit `answer` on a local variable, parameter or other declaration of this file.
fn local_has_mock(context: &Context, declared: Node) -> bool {
    let holder = if declared.kind() == "variable_declarator" {
        parent(declared)
    } else {
        Some(declared)
    };
    let Some(modifiers) = holder.and_then(crate::java::helpers::modifiers) else {
        return false;
    };
    children(modifiers).into_iter().any(|annotation| {
        matches!(annotation.kind(), "annotation" | "marker_annotation")
            && annotation.child_by_field_name("name").is_some_and(|name| {
                context
                    .resolver
                    .class_name(holder.unwrap_or(declared), context.text(name))
                    .as_deref()
                    == Some("org.mockito.Mock")
            })
            && annotation_value(&context.file.text, annotation, "answer").is_none()
    })
}

struct Scan<'c, 'a> {
    context: &'c Context<'a>,
    mocks: Vec<Key>,
    real: Vec<Symbol>,
    scopes: OnceCell<Scopes<'a>>,
}

impl Scan<'_, '_> {
    fn is_mock(&self, receiver: Node) -> bool {
        let context = self.context;
        let Some(key) = expression_key(context, receiver) else {
            return false;
        };
        if self.mocks.contains(&key) || field_of(context, receiver).is_some_and(|(_, field)| field.mock) {
            return true;
        }
        if receiver.kind() != "identifier" || !context.file.text.contains("Mock") {
            return false;
        }
        let scopes = self
            .scopes
            .get_or_init(|| Scopes::of(context.file, context.file.tree.root_node()));
        matches!(
            declaration(context.resolver, scopes, receiver, context.text(receiver)),
            Some(Found::Local(declared)) if local_has_mock(context, declared)
        )
    }

    fn calls_a_mock(&self, root: Node) -> bool {
        let mut found = false;
        crate::engine::source::walk(root, |node| {
            let receiver = node
                .child_by_field_name("object")
                .filter(|_| node.tag() == "method_invocation");
            found = found || receiver.is_some_and(|receiver| self.is_mock(receiver));
        });
        found
    }

    fn visit(&mut self, node: Node) {
        let context = self.context;
        if is_answer_body(context, node) {
            return;
        }
        if node.tag() == "method_invocation" && !self.visit_call(node) {
            return;
        }
        for part in children(node) {
            if super::DECLARATIONS.contains(&part.tag()) && context.suppressed(NAME, part) {
                continue;
            }
            self.visit(part);
        }
    }

    /// Whether the children of the call are scanned too.
    fn visit_call(&mut self, call: Node) -> bool {
        let context = self.context;
        if is_then_call_real_method(context, call) {
            let when = call.child_by_field_name("object");
            let stubbed = when.filter(|when| is_when(context, *when));
            self.real.extend(stubbed.and_then(|when| stubbed_method(context, when)));
            return true;
        }
        if is_do_call_real_method(context, call) {
            let is_called =
                |outer: &Node| outer.kind() == "method_invocation" && outer.child_by_field_name("object") == Some(call);
            let outer = parent(call).filter(is_called);
            self.real.extend(outer.and_then(|outer| symbol_of(context, outer)));
            return true;
        }
        let Some(resolved) = context.resolver.resolve_call(call) else {
            return true;
        };
        if self.real.iter().any(|(declaring, name, parameters)| {
            *declaring == resolved.declaring
                && *name == resolved.method.name
                && *parameters == resolved.method.parameters
        }) {
            return true;
        }
        if resolved.method.detail.access & 0x0010 != 0 {
            return false;
        }
        let Some(receiver) = call.child_by_field_name("object") else {
            return true;
        };
        let guarded = javac_parent(call).is_some_and(|up| is_when(context, up));
        if !self.is_mock(receiver) || guarded {
            return true;
        }
        report_invocation(context, call, receiver);
        true
    }
}

pub fn direct_invocation_on_mock(context: &Context, root: Node) {
    let may_hand_back = context.spelled.1 && context.quiet_in_generated(NAME);
    let has_mockito = [MOCKITO, MOCK].iter().any(|class| context.resolver.index.has(class));
    if !may_hand_back && !has_mockito {
        return;
    }
    let mut scan = Scan {
        context,
        mocks: find_mocks(context),
        real: Vec::new(),
        scopes: OnceCell::new(),
    };
    if may_hand_back || scan.calls_a_mock(root) {
        scan.visit(root);
    }
}

/// The method or constructor called inside a `when(…)`.
fn stubbed_method(context: &Context, when: Node) -> Option<Symbol> {
    let first = *arguments(when).first()?;
    match first.kind() {
        "method_invocation" => symbol_of(context, first),
        "object_creation_expression" => {
            let made = context.resolver.resolve_constructor(first)?;
            Some((made.declaring, made.method.name.clone(), made.method.parameters.clone()))
        }
        _ => None,
    }
}

fn report_invocation(context: &Context, call: Node, receiver: Node) {
    let shown = if receiver.kind() == "field_access" {
        let field = receiver.child_by_field_name("field");
        field.map_or("", |field| context.text(field))
    } else {
        context.text(receiver)
    };
    let message = format!(
        "Methods should not be directly invoked on the mock `{shown}`. Should this be part of a verify(..) call?"
    );
    let mut fixes = Vec::new();
    if parent(call).is_some_and(|up| up.kind() == "expression_statement") {
        let mut fix = Fix::new();
        let verify = qualify_static_import(context, call, "org.mockito.Mockito.verify", &mut fix);
        let verified = format!("{verify}({})", context.text(receiver));
        fixes.push(fix.and(receiver.start_byte(), receiver.end_byte(), verified));
        fixes.push(Fix::new().delete(call.start_byte(), call.end_byte()));
    }
    context.report_fixed(NAME, call, preferred(context, call), &message, &fixes);
}
