//! The entries each method of a class runs under, which `atomicity.rs` reads outside `--spotbugs-exact` (#4057,
//! #4058). A method other code can call is an entry of its own. A private method runs under the entries of the
//! class's methods that call it, on the caller's thread; it is an entry of its own too when nothing in the class's
//! methods calls it, or when any other code of its top-level class names it: a lambda, a method reference, a class
//! declared inside, the enclosing class or a sibling nested class (Java lets each of them call it), since that code
//! may run on another thread. A read and a write count as one thread only when both run under one single entry
//! that is a job's: `run()` of a `Runnable` (a `Thread` is one), `call()` of a `Callable`, or `doJob()` or
//! `doJobWithResult()` of a Play `Job`, found by type, that no
//! code of the top-level class calls or names directly, since a direct call runs it on the caller's thread too, in a
//! class that no class of the file extends, and only for an instance field nothing outside the class's own code
//! names: a private one, or a package-private one of a class no class of the run extends (`package_uses.rs`): a static field is shared by every job instance, each on its own thread. Any other public method of a
//! shared object may run on several threads at once. What remains: one job instance handed to several threads at
//! once runs its `run()` concurrently, and is no longer reported. What the checks need from the rest of the file is
//! read once per top-level class (`Scan`), and only for a class that has a job entry at all.
use super::super::Context;
use super::{Method, PrivateCall};

mod package_uses;

use crate::engine::nodes::sitter::below_root;
use crate::engine::source::{children, named_children, walk};
use crate::java::helpers::{declarators, has_modifier};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use tree_sitter::Node;

pub struct Entries {
    /// Each method by its position in the class's methods: the positions of the entries it runs under.
    under: Vec<BTreeSet<usize>>,
    /// The positions of the job entries.
    jobs: HashSet<usize>,
    /// The class's instance fields that no code outside its own methods touches: class and field name.
    confined: HashSet<(String, String)>,
}

impl Entries {
    /// Whether the two methods use a field on one thread: both under the same single job entry, and the field one
    /// only the job class's own code touches.
    pub fn one_thread(&self, first: usize, second: usize, field: &(String, String)) -> bool {
        let [entry] = self.under[first].iter().copied().collect::<Vec<_>>()[..] else {
            return false;
        };
        self.jobs.contains(&entry) && self.under[first] == self.under[second] && self.confined.contains(field)
    }
}

/// Every method its own entry and none a job: what SpotBugs assumes.
pub fn alone(methods: &[Method]) -> Entries {
    Entries {
        under: (0..methods.len()).map(|at| BTreeSet::from([at])).collect(),
        jobs: HashSet::new(),
        confined: HashSet::new(),
    }
}

const JOBS: [(&str, &str); 4] = [
    ("run", "java.lang.Runnable"),
    ("call", "java.util.concurrent.Callable"),
    ("doJob", "play.jobs.Job"),
    ("doJobWithResult", "play.jobs.Job"),
];

/// The positions and names of the class's bare `run()` when it is a `Runnable`, `call()` when it is a `Callable` and
/// `doJob()` or `doJobWithResult()` when it is a Play `Job`, which its scheduler runs.
fn candidates<'a>(context: &Context<'a>, own: &str, methods: &[Method<'a>]) -> Vec<(usize, &'a str)> {
    let index = context.resolver.index;
    let job = |method: &Method<'a>| {
        let name = method
            .declaration
            .child_by_field_name("name")
            .map(|name| context.file.text_of(name))?;
        let bare = method
            .declaration
            .child_by_field_name("parameters")
            .is_some_and(|list| list.named_child_count() == 0);
        (bare
            && JOBS
                .iter()
                .any(|(job, kind)| name == *job && index.is_subtype(own, kind)))
        .then_some(name)
    };
    methods
        .iter()
        .enumerate()
        .filter_map(|(at, method)| job(method).map(|name| (at, name)))
        .collect()
}

pub fn of<'a>(
    context: &Context<'a>,
    own: &str,
    body: Node<'a>,
    methods: &[Method<'a>],
    calls: &[PrivateCall<'a>],
) -> Entries {
    let candidates = candidates(context, own, methods);
    // Code that may run on another thread inside the class, or a subclass that may call into it: no job at all.
    if candidates.is_empty() || spawns(body) || subclassed(context, own) {
        return alone(methods);
    }
    let scan = Scan::of(context, below_root(body, "program"));
    let index = context.resolver.index;
    let reaching = |declaring: &Option<String>| {
        declaring
            .as_ref()
            .is_none_or(|declaring| declaring == own || index.is_subtype(own, declaring))
    };
    let jobs: HashSet<usize> = candidates
        .iter()
        .filter(|(_, name)| {
            !scan.referenced.contains(*name)
                && !scan
                    .direct
                    .iter()
                    .any(|(called, declaring)| called == name && reaching(declaring))
        })
        .map(|(at, _)| *at)
        .collect();
    if jobs.is_empty() {
        return alone(methods);
    }
    let position: HashMap<usize, usize> = methods
        .iter()
        .enumerate()
        .map(|(at, method)| (method.declaration.id(), at))
        .collect();
    let counted: HashSet<usize> = calls.iter().map(|(_, _, node)| node.id()).collect();
    let escaping = |name: &str| {
        scan.referenced.contains(name)
            || scan
                .invoked
                .iter()
                .any(|(id, called)| called == name && !counted.contains(id))
    };
    let mut under: Vec<BTreeSet<usize>> = methods
        .iter()
        .enumerate()
        .map(|(at, method)| {
            let name = method
                .declaration
                .child_by_field_name("name")
                .map(|name| context.text(name))
                .unwrap_or_default();
            let called = calls.iter().any(|(_, callee, _)| *callee == method.declaration.id());
            let inner = has_modifier(method.declaration, "private") && called && !escaping(name);
            if inner { BTreeSet::new() } else { BTreeSet::from([at]) }
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for (caller, callee, _) in calls {
            let Some(&to) = position.get(callee) else { continue };
            let from = under[*caller].clone();
            let before = under[to].len();
            under[to].extend(from);
            changed |= under[to].len() != before;
        }
    }
    Entries {
        under,
        jobs,
        confined: confined(context, own, body, &scan),
    }
}

/// Whether the class body holds a lambda, a method reference, an anonymous class or a local class.
pub fn spawns(body: Node) -> bool {
    let mut found = false;
    walk(body, |node| {
        found |= match node.kind() {
            "lambda_expression" | "method_reference" => true,
            "object_creation_expression" => {
                node.child_by_field_name("body").is_some()
                    || children(node).iter().any(|part| part.kind() == "class_body")
            }
            kind if kind.ends_with("_declaration") && node.id() != body.id() => {
                matches!(
                    kind,
                    "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration"
                ) && node.parent().is_some_and(|parent| parent.kind() == "block")
            }
            _ => false,
        };
    });
    found
}

/// Whether a class of the file extends the class: its own `run()` may then be called through `super`.
fn subclassed(context: &Context, own: &str) -> bool {
    let index = context.resolver.index;
    context
        .resolver
        .scope
        .names
        .values()
        .any(|name| name != own && index.is_subtype(name, own))
}

/// The class's private or package-private instance fields that the top-level class names only bare or on `this` inside
/// the class body itself, and no other file of the package names: no other object's field and no code of another class
/// can reach them.
fn confined(context: &Context, own: &str, body: Node, scan: &Scan) -> HashSet<(String, String)> {
    let open = |member: Node| {
        ["public", "protected", "static"]
            .iter()
            .any(|modifier| has_modifier(member, modifier))
    };
    let fields = named_children(body)
        .into_iter()
        .filter(|member| member.kind() == "field_declaration" && !open(*member));
    let declared = fields.flat_map(|member| {
        declarators(member)
            .into_iter()
            .map(move |declarator| (has_modifier(member, "private"), declarator))
    });
    let named = declared.filter_map(|(private, declarator)| {
        declarator
            .child_by_field_name("name")
            .map(|name| (private, context.text(name).to_string()))
    });
    let reached = |field: &String| {
        scan.named
            .get(field)
            .is_some_and(|uses| uses.iter().any(|(within, plain)| *within != body.id() || !plain))
    };
    let kept: Vec<(bool, String)> = named.filter(|(_, field)| !reached(field)).collect();
    let shared: Vec<&str> = kept
        .iter()
        .filter(|(private, _)| !private)
        .map(|(_, field)| field.as_str())
        .collect();
    let touched = package_uses::touched(context, own, below_root(body, "program"), &shared);
    kept.iter()
        .filter(|(_, field)| !touched.contains(field))
        .map(|(_, field)| (own.to_string(), field.clone()))
        .collect()
}

/// What the entry checks need from a whole top-level class, read in one walk.
#[derive(Default)]
struct Scan {
    /// Every method invocation: its node id and name.
    invoked: Vec<(usize, String)>,
    /// The names method references give.
    referenced: HashSet<String>,
    /// Each call of an entry's name (`JOBS`) not on `super`: the name and the class it resolves to, if it does.
    direct: Vec<(String, Option<String>)>,
    /// Each name used as a field or a bare identifier: the class body it sits in, and whether it is bare or on
    /// `this`.
    named: HashMap<String, Vec<(usize, bool)>>,
}

thread_local! {
    /// The scans of the file being checked, by top-level class node.
    static SCANS: RefCell<((u64, String, usize), HashMap<usize, Rc<Scan>>)> = RefCell::new(((u64::MAX, String::new(), 0), HashMap::new()));
}

impl Scan {
    fn of(context: &Context, top: Node) -> Rc<Scan> {
        let file = (
            context.project.run,
            context.file.path.clone(),
            context.file.text.as_ptr() as usize,
        );
        SCANS.with(|scans| {
            let mut scans = scans.borrow_mut();
            if scans.0 != file {
                *scans = (file, HashMap::new());
            }
            scans
                .1
                .entry(top.id())
                .or_insert_with(|| Rc::new(Scan::read(context, top)))
                .clone()
        })
    }

    fn read(context: &Context, top: Node) -> Scan {
        let mut scan = Scan::default();
        let mut pending = vec![(top, usize::MAX)];
        while let Some((node, within)) = pending.pop() {
            let text = |part: Node| context.text(part).to_string();
            match node.kind() {
                "method_invocation" => {
                    let name = node.child_by_field_name("name").map(text).unwrap_or_default();
                    let on_super = node
                        .child_by_field_name("object")
                        .is_some_and(|object| object.kind() == "super");
                    if !on_super && JOBS.iter().any(|(job, _)| *job == name) {
                        scan.direct.push((
                            name.clone(),
                            context.resolver.resolve_call(node).map(|call| call.declaring),
                        ));
                    }
                    scan.invoked.push((node.id(), name));
                }
                "method_reference" => scan.referenced.extend(
                    named_children(node)
                        .into_iter()
                        .filter(|part| part.kind() == "identifier")
                        .last()
                        .map(text),
                ),
                "field_access" => {
                    let on_this = node
                        .child_by_field_name("object")
                        .is_some_and(|object| object.kind() == "this");
                    if let Some(field) = node.child_by_field_name("field") {
                        scan.named.entry(text(field)).or_default().push((within, on_this));
                    }
                }
                "identifier" => {
                    let named = node.parent().is_some_and(|parent| {
                        let field = |name: &str| {
                            parent
                                .child_by_field_name(name)
                                .is_some_and(|child| child.id() == node.id())
                        };
                        (parent.kind() == "field_access" && field("field"))
                            || (parent.kind() == "method_invocation" && field("name"))
                    });
                    if !named {
                        scan.named.entry(text(node)).or_default().push((within, true));
                    }
                }
                _ => {}
            }
            let inner = if matches!(node.kind(), "class_body" | "enum_body" | "interface_body") {
                node.id()
            } else {
                within
            };
            pending.extend(children(node).into_iter().map(|child| (child, inner)));
        }
        scan
    }
}
