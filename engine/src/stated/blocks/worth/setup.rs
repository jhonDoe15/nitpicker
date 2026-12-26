use super::passes::plain;
use crate::stated::blocks::parts::{At, FUNCTIONS, Kind};
use crate::stated::blocks::source::{Block, Source};
use regex::Regex;
use std::sync::LazyLock;

const LOGGERS: &[&str] = &["log", "logger", "console", "system"];

static LOG_CHECK: LazyLock<Regex> = LazyLock::new(|| {
    let levels = "trace|debug|info|warn|warning|error|severe|fatal|fine|finer|finest|verbose|config|level";
    let kinds = "log|logger|logging|tracing|anytracing|entry|exit|event|audit|dump";
    Regex::new(&format!("(?i)^(?:is_?(?:{levels}|{kinds})_?enabled|is_?loggable)$")).expect("a pattern")
});

fn callee<'t>(source: &Source<'t>, call: At) -> Option<&'t str> {
    let called = source.tree.bare(source.tree.child(call, 0)?);
    let name = if source.tree.kind(called) == Kind::Member {
        source.tree.last_child(called)?
    } else {
        called
    };
    Some(source.written(name))
}

fn hook(source: &Source, at: At) -> bool {
    let at = source.tree.bare(at);
    let named = callee(source, at).filter(|_| source.tree.kind(at) == Kind::Call);
    let after = named
        .and_then(|name| name.strip_prefix("use"))
        .and_then(|rest| rest.chars().next());
    !source.java && after.is_some_and(char::is_uppercase)
}

fn logger(source: &Source, mut at: At) -> bool {
    let tree = &source.tree;
    loop {
        at = tree.bare(at);
        let name = match tree.kind(at) {
            Kind::Member => tree.last_child(at),
            Kind::Name | Kind::Property => Some(at),
            _ => None,
        };
        let known = name.map(|name| source.written(name).trim_matches('_').to_ascii_lowercase());
        if known.is_some_and(|name| LOGGERS.contains(&name.as_str())) {
            return true;
        }
        match tree.child(at, 0).filter(|_| tree.is(at, &[Kind::Member, Kind::Call])) {
            Some(inner) => at = inner,
            None => return false,
        }
    }
}

fn logs(source: &Source, call: At) -> bool {
    let tree = &source.tree;
    let called = tree
        .child(call, 0)
        .filter(|_| tree.kind(call) == Kind::Call)
        .map(|called| tree.bare(called));
    let receiver = called
        .filter(|called| tree.kind(*called) == Kind::Member)
        .and_then(|called| tree.child(called, 0));
    receiver.is_some_and(|receiver| logger(source, receiver))
}

fn checks_a_log(source: &Source, at: At) -> bool {
    let tree = &source.tree;
    let test = tree
        .child(at, 0)
        .filter(|_| tree.kind(at) == Kind::If && tree.child(at, 2).is_none());
    test.is_some_and(|test| {
        let mut calls = tree.within(test).filter(|inner| tree.kind(*inner) == Kind::Call);
        calls.any(|call| callee(source, call).is_some_and(|name| LOG_CHECK.is_match(name)))
    })
}

pub fn behind_a_log_check(source: &Source, block: &Block) -> bool {
    let own = source
        .tree
        .above(block.first())
        .take_while(|up| !source.tree.is(*up, FUNCTIONS));
    own.into_iter().any(|up| checks_a_log(source, up))
}

fn only_logs(source: &Source, at: At) -> bool {
    let tree = &source.tree;
    match tree.kind(at) {
        Kind::Block => tree.child(at, 0).is_some() && tree.children(at).all(|inner| only_logs(source, inner)),
        Kind::If => tree.child(at, 2).is_none() && tree.child(at, 1).is_some_and(|then| only_logs(source, then)),
        Kind::Expression => tree
            .child(at, 0)
            .is_some_and(|written| logs(source, tree.bare(written))),
        _ => false,
    }
}

fn reads(source: &Source, at: At) -> bool {
    let mut at = source.tree.bare(at);
    while source.tree.kind(at) == Kind::Member {
        match source.tree.child(at, 0) {
            Some(object) => at = source.tree.bare(object),
            None => return false,
        }
    }
    source.tree.is(at, &[Kind::Name, Kind::This])
}

fn leaves(source: &Source, at: At) -> bool {
    match source.tree.kind(at) {
        Kind::Return | Kind::Throw => true,
        Kind::Block => {
            source.tree.child(at, 1).is_none() && source.tree.child(at, 0).is_some_and(|only| leaves(source, only))
        }
        _ => false,
    }
}

pub fn is(source: &Source, statement: At) -> bool {
    let tree = &source.tree;
    match tree.kind(statement) {
        Kind::Declaration => {
            let declared = tree
                .children(statement)
                .filter(|child| tree.kind(*child) == Kind::Declarator);
            let mut values = declared.filter_map(|declarator| tree.child(declarator, 1));
            values.all(|value| reads(source, value) || hook(source, value))
        }
        Kind::Expression => {
            only_logs(source, statement) || tree.child(statement, 0).is_some_and(|written| hook(source, written))
        }
        Kind::If => {
            let then = tree.child(statement, 1).filter(|_| tree.child(statement, 2).is_none());
            only_logs(source, statement)
                || checks_a_log(source, statement)
                || then.is_some_and(|then| leaves(source, then))
        }
        Kind::Return => tree
            .child(statement, 0)
            .is_none_or(|value| plain(source, value) && !tree.has(value, &[Kind::Call, Kind::New])),
        Kind::Break | Kind::Continue | Kind::Jump | Kind::Empty => true,
        _ => false,
    }
}
