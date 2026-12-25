//! `subscription-handles.mts` of the ESLint plugin: which calls subscribe, which receivers end on their own, and
//! whether what a call returns is something that releases the subscription.
pub mod release_handle;

use crate::typescript::rules::runtime::lifecycles::close::is_close_name;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const SPACE: &str = r"[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]";

static SUBSCRIBING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:on[A-Z_]|subscribe|listen|watch|observe|autorun|addListener|addEventListener|register[A-Z])")
        .expect("pattern")
});
static ONE_SHOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^once").expect("pattern"));
static BOUNDED_RECEIVER: LazyLock<Regex> = LazyLock::new(|| {
    let bounded = r"(?-u:\b)(?:take|takeUntil|takeUntilDestroyed|takeWhile|first|last|toPromise)\(";
    let pattern = format!(r"{bounded}|[hH]ttp|\.pipe\({SPACE}*(?:take|first)");
    Regex::new(&pattern).expect("pattern")
});

/// `calleeProperty`: the name a call's callee ends in, for a plain member or an identifier.
pub fn callee_property(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") && !callee.flag("computed") {
        return callee.node("property")?.name().map(Cow::into_owned);
    }
    if callee.is("Identifier") {
        callee.name().map(Cow::into_owned)
    } else {
        None
    }
}

/// `subscribingName`: the name of a call that subscribes, unless it is a one-shot or an own `register` method.
pub fn subscribing_name(call: Node) -> Option<String> {
    let name = callee_property(call)?;
    let callee = call.node("callee")?;
    let own = callee.is("MemberExpression") && callee.node("object").is_some_and(|object| object.is("ThisExpression"));
    let subscribes = SUBSCRIBING.is_match(&name) && !ONE_SHOT.is_match(&name) && !(own && name.starts_with("register"));
    subscribes.then_some(name)
}

/// `boundedReceiver`: the receiver's text shows that the source ends on its own.
pub fn bounded_receiver(text: &str, call: Node) -> bool {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
    let Some(object) = callee.and_then(|callee| callee.node("object")) else {
        return false;
    };
    BOUNDED_RECEIVER.is_match(&text[object.start() as usize..object.end() as usize])
}

/// `ownedEmitter`: the call subscribes to a `this.field` that the class initializes with `new`.
pub fn owned_emitter(class_body: Node, call: Node) -> bool {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"));
    let receiver = callee
        .and_then(|callee| callee.node("object"))
        .filter(|object| object.is("MemberExpression"));
    let Some(receiver) = receiver.filter(|receiver| {
        receiver
            .node("object")
            .is_some_and(|object| object.is("ThisExpression"))
    }) else {
        return false;
    };
    let field = receiver.node("property").and_then(|property| property.name());
    class_body.nodes("body").into_iter().any(|member| {
        member.is("PropertyDefinition")
            && member.node("key").and_then(|key| key.name()) == field
            && member.node("value").is_some_and(|value| value.is("NewExpression"))
    })
}

/// `releasingClass`: the class has a method that closes or destroys it.
pub fn releasing_class(class_body: Node) -> bool {
    class_body.nodes("body").into_iter().any(|member| {
        let name = member
            .is("MethodDefinition")
            .then(|| member.node("key").and_then(|key| key.name()))
            .flatten();
        name.is_some_and(|name| is_close_name(Some(&name)) || name == "ngOnDestroy")
    })
}
