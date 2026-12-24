use crate::rust::rules::support::{View, reads};

struct Parameter<'f> {
    name: &'f str,
    optional: bool,
}

pub fn by_caller(view: &View, function: u32, call: u32) -> bool {
    let parameters = parameters(view, function);
    let start = |node: u32| view.nodes[node as usize].start;
    let holds = |node: u32| start(node) <= start(call) && start(call) < view.nodes[node as usize].end;
    !parameters.is_empty()
        && view.below(function).filter(|node| start(*node) < start(call)).any(|node| {
            let asked = match view.kind(node) {
                "if_expression" => view.field(node, "condition"),
                "match_expression" => view.field(node, "value"),
                _ => None,
            };
            let Some(asked) = asked else { return false };
            let leaves = || view.below(node).any(|inner| view.kind(inner) == "return_expression");
            let told = parameters.iter().any(|one| one.optional && reads(view, asked, one.name));
            told && (holds(node) || leaves())
                || holds(node) && parameters.iter().any(|one| picks_a_variant(view.text(asked), one.name))
        })
}

fn picks_a_variant(asked: &str, name: &str) -> bool {
    let bare = |text: &str| text.trim().trim_start_matches(['&', '*']) == name;
    let compared = asked.split("&&").flat_map(|part| part.split("||")).any(|part| {
        let sides = part.split_once("==").or_else(|| part.split_once("!="));
        sides.is_some_and(|(left, right)| bare(left) && right.contains("::"))
    });
    let matched = asked.split("matches!(").skip(1).any(|rest| rest.split(',').next().is_some_and(bare));
    let opened = asked.starts_with("let ") && asked.rsplit_once('=').is_some_and(|(_, value)| bare(value));
    let listed = asked.strip_prefix('(').and_then(|list| list.strip_suffix(')'));
    let among = listed.is_some_and(|list| list.split(',').any(bare));
    bare(asked) || among || compared || matched || opened
}

fn parameters<'f>(view: &View<'f>, function: u32) -> Vec<Parameter<'f>> {
    let Some(list) = view.field(function, "parameters") else { return Vec::new() };
    let typed = view.children(list).iter().filter_map(|one| view.field(*one, "pattern").zip(view.field(*one, "type")));
    let parameter = |(pattern, ty): (u32, u32)| {
        let ty = view.text(ty);
        Parameter { name: view.text(pattern), optional: ty == "bool" || ty.starts_with("Option<") }
    };
    typed.map(parameter).collect()
}
