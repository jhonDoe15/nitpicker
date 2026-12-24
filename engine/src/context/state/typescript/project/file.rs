use super::classes::Classes;
use super::receiver::{Bindings, Receiver, Verdict, judge};
use super::summary::{class_name, text};
use crate::context::state::facts::{Body, Declared, Open, writes};
use crate::context::state::typescript::values::member_name;
use crate::context::state::typescript::{Lower, owners, written};
use crate::typescript::ParsedFile;
use crate::typescript::rules::support::view::{Node, View};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
pub struct Touched {
    pub bodies: Vec<Body>,
    pub opened: HashSet<String>,
    pub shared: HashSet<String>,
    pub written: HashSet<String>,
}

#[derive(Default)]
pub struct Loose {
    pub written: bool,
    pub shared: bool,
}

pub struct Own {
    pub class: Option<usize>,
    pub declared: Declared,
    pub written: HashSet<String>,
    pub shared: HashSet<String>,
}

#[derive(Default)]
pub struct Read {
    pub owners: Vec<Own>,
    pub touched: Vec<(usize, Touched)>,
    pub loose: HashMap<(usize, String), Loose>,
    pub reflected: HashSet<usize>,
    pub bound: HashSet<usize>,
}

#[derive(Clone, Copy)]
struct Hit<'v> {
    node: Node<'v>,
    other: bool,
}

type Hits<'v> = BTreeMap<usize, Vec<Hit<'v>>>;

fn lower<'a>(file: &'a ParsedFile, owner: String) -> Lower<'a> {
    Lower { text: file.text, lines: Some(&file.lines), owner, whole: true, ..Lower::default() }
}

fn scan<'v>(classes: &Classes, bindings: &Bindings, program: Node<'v>, read: &mut Read) -> Hits<'v> {
    let probe = Lower::default();
    let mut hits = Hits::new();
    for node in program.descendants() {
        if node.is("CallExpression") || node.is("NewExpression") {
            handed(classes, bindings, node, read);
        }
        let Some(object) = node.node("object").filter(|_| node.is("MemberExpression")) else { continue };
        let receiver = bindings.of_object(object);
        let Some(name) = member_name(node) else {
            if let (Receiver::This(class) | Receiver::Exact(class) | Receiver::Typed(class), true) =
                (receiver, written(node))
            {
                read.reflected.insert(class);
            }
            continue;
        };
        for &owner in classes.holders.get(name.as_str()).into_iter().flatten() {
            match judge(classes, &receiver, owner) {
                Verdict::Ours => {
                    let other = !matches!(object.kind(), "ThisExpression");
                    hits.entry(owner).or_default().push(Hit { node, other });
                }
                Verdict::Unsure => {
                    let loose = read.loose.entry((owner, name.clone())).or_default();
                    loose.written |= written(node);
                    loose.shared |= probe.escapes(node);
                }
                Verdict::NotOurs => {}
            }
        }
    }
    hits
}

fn handed(classes: &Classes, bindings: &Bindings, call: Node, read: &mut Read) {
    let arguments = call.nodes("arguments");
    for argument in arguments.iter().filter(|it| it.is("Identifier")) {
        if let Receiver::Exact(class) = bindings.of_object(*argument) {
            let named = argument.text("name").is_some_and(|it| it == classes.list[class].name);
            read.bound.extend(named.then_some(class));
        }
    }
    let callee = call.node("callee");
    let assigns = callee.is_some_and(|it| {
        text(it, "object").is_some_and(|it| it == "Object") && text(it, "property").is_some_and(|it| it == "assign")
    });
    let Some((target, sources)) = arguments.split_first().filter(|_| assigns) else { return };
    match bindings.of_object(*target) {
        Receiver::This(class) | Receiver::Exact(class) | Receiver::Typed(class) => {
            read.reflected.insert(class);
        }
        Receiver::Plain => {}
        Receiver::Unknown if target.is("ObjectExpression") => {}
        Receiver::Unknown => {
            let keys = sources.iter().flat_map(|it| it.nodes("properties")).filter_map(|it| text(it, "key"));
            for name in keys {
                for &owner in classes.holders.get(name.as_str()).into_iter().flatten() {
                    read.loose.entry((owner, name.clone())).or_default().written = true;
                }
            }
        }
    }
}

fn function_name(function: Node) -> String {
    let holder = function.parent();
    let own = text(function, "id");
    let bound = holder.and_then(|it| text(it, "key").or_else(|| text(it, "id")));
    let name = own.or(bound).unwrap_or_else(|| "<anonymous>".to_string());
    let class = function.ancestors().find_map(|it| class_name(it).filter(|_| it.kind().starts_with("Class")));
    class.map_or_else(|| name.clone(), |class| format!("{class}.{name}"))
}

fn external(file: &ParsedFile, path: Option<&str>, classes: &Classes, owner: usize, hits: &[Hit]) -> Touched {
    let mut lower = lower(file, String::new());
    lower.foreign = true;
    lower.fields = classes.list[owner].fields.clone();
    lower.known = hits.iter().map(|hit| (hit.node.index, hit.other)).collect();
    let (mut bodies, mut seen) = (Vec::new(), HashSet::new());
    for hit in hits {
        let around = hit.node.ancestors().filter(|it| it.kind().contains("Function"));
        let Some(function) = around.last().filter(|function| seen.insert(function.index)) else { continue };
        bodies.push(lower.body(function_name(function), false, function));
        bodies.append(&mut lower.deferred);
    }
    bodies.retain(|body| writes(&body.steps));
    for body in &mut bodies {
        body.deferred = true;
        body.file = path.map(str::to_string);
    }
    let mut touched = Touched { bodies, ..Touched::default() };
    for hit in hits {
        let Some(name) = member_name(hit.node) else { continue };
        if lower.escapes(hit.node) {
            touched.shared.insert(name.clone());
        }
        if written(hit.node) && !lower.accounted.contains(&hit.node.index) {
            touched.opened.insert(name);
        }
    }
    touched.shared.extend(lower.shared);
    touched.written = lower.written;
    touched
}

pub fn of(file: &ParsedFile, at: usize, paths: &[String], classes: &Classes) -> Read {
    let view = View::of(file.program, file.halves);
    let program = view.program();
    let bindings = Bindings::of(classes, at, program);
    let mut read = Read::default();
    let mut hits = scan(classes, &bindings, program, &mut read);
    for node in view.nodes() {
        match node.kind() {
            "ClassDeclaration" | "ClassExpression" => {
                let name = class_name(node);
                let class = name.and_then(|name| classes.named(at, &name)).filter(|id| classes.list[*id].file == at);
                let within = |hit: &Hit| hit.node.start() >= node.start() && hit.node.end() <= node.end();
                let (inside, outside): (Vec<Hit>, Vec<Hit>) =
                    class.and_then(|id| hits.remove(&id)).unwrap_or_default().into_iter().partition(within);
                if let Some(id) = class.filter(|_| !outside.is_empty()) {
                    hits.insert(id, outside);
                }
                let mut lower = lower(file, String::new());
                lower.known = inside.iter().map(|hit| (hit.node.index, hit.other)).collect();
                let (mut declared, assigned, mut shared, accounted) = owners::class_parts(lower, node);
                for hit in &inside {
                    let Some(name) = member_name(hit.node) else { continue };
                    let probe = Lower::default();
                    if probe.escapes(hit.node) {
                        shared.insert(name.clone());
                    }
                    if written(hit.node) && !accounted.contains(&hit.node.index) {
                        for field in declared.fields.iter_mut().filter(|field| field.name == name) {
                            field.open.get_or_insert(Open::Unrecognised);
                        }
                    }
                }
                read.owners.push(Own { class, declared, written: assigned, shared });
            }
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" => {
                let component = owners::component(lower(file, String::new()), node);
                read.owners.extend(component.map(|declared| Own {
                    class: None,
                    declared,
                    written: HashSet::new(),
                    shared: HashSet::new(),
                }));
            }
            _ => {}
        }
    }
    for (owner, hits) in hits {
        let path = (classes.list[owner].file != at).then_some(paths[at].as_str());
        read.touched.push((owner, external(file, path, classes, owner, &hits)));
    }
    read
}
