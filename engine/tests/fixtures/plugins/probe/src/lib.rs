wit_bindgen::generate!({ path: "../../../../wit", world: "plugin" });

use exports::nitpicker::rule::rule::{Guest, Report};
use nitpicker::rule::java::{self, Answer};
use nitpicker::rule::tree::{self, Node};
use nitpicker::rule::{source, typescript};

fn kind(node: Option<Node>) -> String {
    node.map_or("-".into(), |node| tree::name_text(tree::kind(node)))
}

fn answer(found: Answer) -> &'static str {
    match found {
        Answer::Yes => "yes",
        Answer::No => "no",
        Answer::Unknown => "unknown",
    }
}

fn fields(node: Node) -> String {
    let names: Vec<String> = tree::fields(node).into_iter().map(|field| {
        let count = tree::field(node, field).len();
        let one = tree::child(node, field).map_or(String::new(), |child| format!(":{}", kind(Some(child))));
        format!("{}={count}{one}", tree::name_text(field))
    }).collect();
    names.join(",")
}

fn semantics(node: Node) -> String {
    if source::language() == "java" {
        let ask = |name: &str| format!("{}/{}/{}", answer(java::type_is(node, name)), answer(java::subtype_of(node, name)), answer(java::annotated(node, name)));
        return format!("{} {}", ask("Deprecated"), ask("java.lang.Object"));
    }
    let imported = typescript::imported_as(node).map_or("-".into(), |found| format!("{}#{}", found.module, found.name));
    let declared = typescript::declaration(node).map_or("-".into(), |found| format!("{}@{}", kind(Some(found)), tree::place(found).line));
    format!("{imported} {declared}")
}

/// The nodes under `node` by `children`, not entering the `stop` kinds: what `descendants` must agree with.
fn walked(node: Node, stop: &[tree::Name], found: &mut Vec<(Node, tree::Name)>) {
    for child in tree::children(node) {
        let kind = tree::kind(child);
        found.push((child, kind));
        if !stop.contains(&kind) {
            walked(child, stop, found);
        }
    }
}

fn descendants(node: Node) -> String {
    let Some(parent) = tree::parent(node) else { return "-".into() };
    let stop = [tree::name_of("BlockStatement"), tree::name_of("Block")];
    let (listed, mut expected) = (tree::descendants(parent, &[], &stop), Vec::new());
    walked(parent, &stop, &mut expected);
    let all = tree::descendants(parent, &[], &[]);
    let mut everything = Vec::new();
    walked(parent, &[], &mut everything);
    let asked = [tree::kind(node), tree::name_of("BlockStatement")];
    let only: Vec<_> = expected.iter().copied().filter(|(_, kind)| asked.contains(kind)).collect();
    let kinds: Vec<String> = listed.iter().map(|(_, kind)| tree::name_text(*kind)).collect();
    let agrees = listed == expected && all == everything && tree::descendants(parent, &asked, &stop) == only;
    format!("{} agrees={agrees}", kinds.join(","))
}

struct Probe;

impl Guest for Probe {
    fn check(node: Node) -> Result<Vec<Report>, String> {
        let place = tree::place(node);
        let named = tree::name_of("name");
        let mut captures = vec![
            ("kind".to_string(), kind(Some(node))),
            ("place".into(), format!("{}:{}-{}:{}@{}..{}", place.line, place.column, place.end_line, place.end_column, place.start, place.end)),
            ("text".into(), tree::text(node)),
            ("parent".into(), kind(tree::parent(node))),
            ("children".into(), tree::children(node).iter().map(|child| kind(Some(*child))).collect::<Vec<_>>().join(",")),
            ("siblings".into(), format!("{}<>{}", kind(tree::previous_sibling(node)), kind(tree::next_sibling(node)))),
            ("in".into(), tree::field_of(node).map_or("-".into(), tree::name_text)),
            ("fields".into(), fields(node)),
            ("name".into(), tree::attribute(node, named).unwrap_or_else(|| "-".into())),
            ("named".into(), tree::is_named(node).to_string()),
            ("file".into(), format!("{} {}", source::path(), source::language())),
            ("line".into(), source::line(place.line).unwrap_or_default()),
            ("self".into(), (source::capture("SELF") == vec![node]).to_string()),
            ("semantics".into(), semantics(node)),
            ("descendants".into(), descendants(node)),
        ];
        if source::line(0).is_some() || source::line(u32::MAX).is_some() {
            captures.push(("lines".into(), "outside".into()));
        }
        Ok(vec![Report { node, captures }])
    }
}

export!(Probe);
