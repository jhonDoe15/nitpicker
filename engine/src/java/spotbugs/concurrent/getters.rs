//! UG_SYNC_SET_UNSYNC_GET, measured: an instance method `getX` that is neither `synchronized` nor private, next to a
//! `synchronized` instance method `setX` of the same class (same suffix, any parameters and results, an empty suffix
//! too). Reported on the first line of the getter's code, placed on the setter. SpotBugs visits every method of the
//! class file, so a getter Lombok wrote counts too: it is read from the class file (the same access filter, and the
//! lowest line of its line table) and matched with a hand-written synchronized setter. Lombok writes no synchronized
//! setter. SpotBugs keeps one getter and one setter per suffix, the last of each in source order, so overloads report
//! once, on the last pair.
use super::super::classes::lines;
use super::super::{Context, lombok, names, place};
use crate::java::helpers::has_modifier;
use crate::java::types::compiled::{ACC_NATIVE, ACC_PRIVATE, ACC_STATIC, ACC_SYNCHRONIZED};
use tree_sitter::Node;

pub const PATTERN: &str = "UG_SYNC_SET_UNSYNC_GET";

fn named<'a>(context: &Context<'a>, method: Node<'a>, prefix: &str) -> Option<&'a str> {
    let name = method.child_by_field_name("name")?;
    context.file.text_of(name).strip_prefix(prefix)
}

pub fn check<'a>(context: &Context<'a>, own: &str, class: Node<'a>, members: &[Node<'a>]) {
    let methods: Vec<Node> = members
        .iter()
        .copied()
        .filter(|member| member.kind() == "method_declaration" && !has_modifier(*member, "static"))
        .collect();
    let eligible = |getter: &Node| {
        !has_modifier(*getter, "synchronized")
            && !has_modifier(*getter, "private")
            && getter.child_by_field_name("body").is_some()
    };
    for getter in &methods {
        let Some(suffix) = named(context, *getter, "get") else {
            continue;
        };
        if !eligible(getter) {
            continue;
        }
        let last = methods
            .iter()
            .rev()
            .find(|other| named(context, **other, "get") == Some(suffix) && eligible(other));
        if last.map(|other| other.id()) != Some(getter.id()) {
            continue;
        }
        let setter = methods
            .iter()
            .rev()
            .find(|setter| has_modifier(**setter, "synchronized") && named(context, **setter, "set") == Some(suffix));
        let (Some(setter), Some(line)) = (setter, lines::method_start(context, *getter)) else {
            continue;
        };
        let (get, set) = (
            names::method(context, own, *getter, None),
            names::method(context, own, *setter, None),
        );
        let message = format!("{get} is unsynchronized, {set} is synchronized");
        context.report_listed(
            PATTERN,
            *getter,
            line,
            message,
            place::function(&set),
            2,
            vec![get, set],
        );
    }
    for m in lombok::written(context, own) {
        let Some(suffix) = m.name.strip_prefix("get") else {
            continue;
        };
        if m.access & (ACC_PRIVATE | ACC_STATIC | ACC_NATIVE) != 0 || m.access & ACC_SYNCHRONIZED != 0 {
            continue;
        }
        let setter = methods
            .iter()
            .find(|setter| has_modifier(**setter, "synchronized") && named(context, **setter, "set") == Some(suffix));
        let (Some(setter), Some(line)) = (setter, m.line) else {
            continue;
        };
        let (get, set) = (
            lombok::label(context, own, m),
            names::method(context, own, *setter, None),
        );
        let message = format!("{get} is unsynchronized, {set} is synchronized");
        context.report_listed(PATTERN, class, line, message, place::function(&set), 2, vec![get, set]);
    }
}
