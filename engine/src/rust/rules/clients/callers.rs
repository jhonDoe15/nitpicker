use super::Function;
use crate::rust::rules::support::{View, callee};

const RARE: &[&str] = &[
    "main",
    "new",
    "default",
    "init",
    "setup",
    "start",
    "startup",
    "boot",
    "bootstrap",
    "connect",
    "build",
    "configure",
    "login",
    "signin",
    "auth",
    "authenticate",
    "authorize",
    "oauth",
    "register",
    "download",
    "install",
    "upgrade",
];

pub(super) struct MethodCall {
    pub name: String,
    pub repeats: bool,
    pub from: Function,
}

pub fn method_name(view: &View, call: u32) -> Option<String> {
    let function = view.field(call, "function")?;
    let kind = view.kind(function);
    let method = matches!(kind, "field_expression" | "scoped_identifier");
    callee(view, call).filter(|_| method).map(str::to_string)
}

pub fn runs_rarely(caller: &str) -> bool {
    let spoken = caller.replace("log_in", "login").replace("sign_in", "signin");
    spoken.split('_').any(|word| RARE.contains(&word))
}
