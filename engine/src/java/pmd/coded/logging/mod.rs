//! Ports of PMD rules written in Java about log calls.
mod format;
mod guard;

use super::Port;
use super::ctx::Ctx;

pub(super) fn log_message(ctx: &Ctx, call: u32) -> Option<u32> {
    let name = ctx.method_name(call);
    if !matches!(
        name.as_str(),
        "trace"
            | "debug"
            | "info"
            | "warn"
            | "error"
            | "fatal"
            | "log"
            | "fine"
            | "finer"
            | "finest"
            | "warning"
            | "severe"
    ) {
        return None;
    }
    let receiver = ctx.qualifier(call)?;
    let implicit_log =
        ctx.type_of(receiver).is_none() && matches!(ctx.source_text(receiver), "log" | "LOG" | "logger" | "LOGGER");
    if !implicit_log && !format::logger_call(ctx, call) && !ctx.type_is(receiver, "java.util.logging.Logger") {
        return None;
    }
    let list = ctx.kid(call, "ArgumentList")?;
    let first = ctx.nth(list, 0)?;
    let marker = ctx.type_is(first, "org.slf4j.Marker") || ctx.type_is(first, "org.apache.logging.log4j.Marker");
    if name == "log" || marker {
        ctx.nth(list, 1)
    } else {
        Some(first)
    }
}

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "GuardLogStatementRule" => guard::guard_log_statement,
        "InvalidLogMessageFormatRule" => format::invalid_log_message_format,
        _ => return None,
    })
}
