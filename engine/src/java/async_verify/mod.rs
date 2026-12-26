//! `UnawaitedAsyncVerificationInTest` (#4968): a Spring context test verifies a mock right away, while the code
//! under test calls that method only from work it hands to another thread. A positive verification then passes or
//! fails by timing, and `never()` passes before the work had a chance to run.
mod calls;

use super::fields::Fields;
use super::helpers::{declarators, report};
use super::serial_fixtures::is_test_source;
use super::types::model::Type;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver};
use crate::engine::source::{SourceFile, Up, children, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::helpers::annotated;
use calls::Sites;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use tree_sitter::Node;

pub const ID: &str = "UnawaitedAsyncVerificationInTest";

const MOCKS: [&str; 4] = ["MockitoBean", "MockBean", "MockitoSpyBean", "SpyBean"];

/// Verification modes that look at what has happened so far and do not wait.
const AT_ONCE: [&str; 6] = ["times(", "never(", "atLeast(", "atLeastOnce(", "atMost(", "only("];

/// Words of a method name that may wait for other threads.
const WAITS: [&str; 18] = [
    "await",
    "wait",
    "waits",
    "sleep",
    "join",
    "latch",
    "until",
    "eventually",
    "poll",
    "flush",
    "drain",
    "sync",
    "synchronize",
    "complete",
    "terminate",
    "timeout",
    "acquire",
    "take",
];

/// Text in a test file or its base classes that shows it waits, or stubs the mock to signal when it is called.
const SIGNALS: [&str; 8] = [
    "Awaitility",
    "CountDownLatch",
    "Semaphore",
    "BlockingQueue",
    "doAnswer",
    "willAnswer",
    "thenAnswer",
    "sleep(",
];

const TESTS: [&str; 3] = ["Test", "ParameterizedTest", "RepeatedTest"];

#[derive(Default)]
pub struct UnawaitedAsyncVerificationInTest {
    read: OnceLock<Read>,
}

/// What the whole run says, read when the first test asks.
struct Read {
    sites: Sites,
    /// Whether a test source may put another executor into the context.
    replaced: bool,
}

fn may_replace_executor(text: &str) -> bool {
    let declares = ["@Bean", "@MockitoBean", "@MockBean"]
        .iter()
        .any(|mark| text.contains(mark));
    let context = text.contains("SpringBootTest") || text.contains("TestConfiguration");
    let inline = context && calls::INLINE.iter().any(|mark| text.contains(mark));
    (declares && text.contains("Executor")) || inline || text.contains("AsyncConfigurer")
}

fn read(project: &JavaProject, is_test: &dyn Fn(&str) -> bool) -> Read {
    let replaced = project
        .sources
        .values()
        .filter(|path| is_test(path))
        .any(|path| std::fs::read_to_string(path).is_ok_and(|text| may_replace_executor(&text)));
    Read {
        sites: calls::sites(project, is_test),
        replaced,
    }
}

fn ancestor<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    std::iter::successors(node.up(), super::super::engine::source::Up::up).find(|outer| outer.kind() == kind)
}

/// Whether the node sits in a class that starts the whole application context.
fn in_context_test(file: &SourceFile, node: Node) -> bool {
    std::iter::successors(node.up(), super::super::engine::source::Up::up)
        .filter(|outer| outer.kind() == "class_declaration" && annotated(file, *outer, &["SpringBootTest"]))
        .any(|class| {
            !class
                .field("body")
                .is_some_and(|body| file.text[class.start_byte()..body.start_byte()].contains("classes"))
        })
}

/// Whether a base class of the test may hold a wait: a library one, or a source that shows one.
fn base_may_wait(project: &JavaProject, resolver: &Resolver, test: Node) -> bool {
    let Some(class) = ancestor(test, "class_declaration") else {
        return true;
    };
    let Some(written) = class.field("superclass").and_then(|parent| parent.named_child(0)) else {
        return false;
    };
    let mut parent = resolver.class_name(class, resolver.file.text_of(written));
    while let Some(name) = parent.filter(|name| name != "java.lang.Object") {
        let Some(path) = project.sources.get(&name) else {
            return true;
        };
        let waits = std::fs::read_to_string(path).map_or(true, |text| {
            SIGNALS
                .iter()
                .chain(&["await", ".join(", "timeout("])
                .any(|mark| text.contains(mark))
        });
        if waits {
            return true;
        }
        parent = project.index.get(&name).and_then(|info| info.superclass.clone());
    }
    false
}

/// The fields that hold a mock bean, by name, with the class of each.
fn mocks(resolver: &Resolver) -> HashMap<String, String> {
    let mut found = HashMap::new();
    walk(resolver.file.tree.root_node(), |node| {
        if node.kind() != "field_declaration" || !annotated(resolver.file, node, &MOCKS) {
            return;
        }
        for declarator in declarators(node) {
            let Some(name) = declarator.field("name") else { continue };
            if let Some(Type::Class(class, _)) = resolver.declared_type(node, Some(declarator)) {
                found.insert(resolver.file.text_of(name).to_string(), class);
            }
        }
    });
    found
}

/// Whether the call reads a future: `get()` without arguments on one, or on a value of an unknown type.
fn reads_future(resolver: &Resolver, call: Node) -> bool {
    let bare = call
        .field("arguments")
        .is_some_and(|list| list.named_child_count() == 0);
    let kind = call.field("object").and_then(|object| resolver.type_of(object));
    bare && kind.is_none_or(|kind| kind.name().ends_with("Future") || kind.name().ends_with("Task"))
}

fn waits(name: &str) -> bool {
    let mut words: Vec<String> = vec![String::new()];
    for letter in name.chars() {
        if letter.is_uppercase() || letter == '_' {
            words.push(String::new());
        }
        if letter != '_' {
            words.last_mut().expect("a word").extend(letter.to_lowercase());
        }
    }
    name == "after" || words.iter().any(|word| WAITS.contains(&word.as_str()))
}

/// Whether the call is the verification itself, whose method name says nothing about waiting.
fn verifies(file: &SourceFile, call: Node) -> bool {
    let object = call
        .field("object")
        .filter(|object| object.kind() == "method_invocation");
    object
        .and_then(|object| object.field("name"))
        .is_some_and(|name| file.text_of(name) == "verify")
}

/// The methods the file declares, by name.
fn declared(file: &SourceFile) -> HashMap<&str, Vec<Node<'_>>> {
    let mut found: HashMap<&str, Vec<Node>> = HashMap::new();
    walk(file.tree.root_node(), |node| {
        if node.kind() == "method_declaration"
            && let Some(name) = node.field("name")
        {
            found.entry(file.text_of(name)).or_default().push(node);
        }
    });
    found
}

/// Whether the test, the set-up methods of its file or a method of the file either one calls may wait.
fn may_wait<'t>(resolver: &Resolver, methods: &HashMap<&str, Vec<Node<'t>>>, test: Node<'t>) -> bool {
    let file = resolver.file;
    let set_up = methods
        .values()
        .flatten()
        .filter(|method| annotated(file, **method, &["BeforeEach", "Before"]));
    let mut pending: Vec<Node> = set_up.copied().chain([test]).collect();
    let mut seen = HashSet::new();
    let mut found = false;
    while let Some(method) = pending.pop() {
        if !seen.insert(method.id()) {
            continue;
        }
        walk(method, |node| {
            let Some(name) = (node.kind() == "method_invocation")
                .then(|| node.field("name"))
                .flatten()
            else {
                return;
            };
            let name = file.text_of(name);
            if verifies(file, node) {
                return;
            }
            found |= waits(name) || name == "get" && reads_future(resolver, node);
            pending.extend(methods.get(name).into_iter().flatten().copied());
        });
    }
    found
}

/// The mock's field and the method, when the call is `verify(field[, mode]).method(..)` with a mode that does not
/// wait.
fn verification<'f>(file: &'f SourceFile, call: Node) -> Option<(&'f str, &'f str)> {
    let verify = call
        .field("object")
        .filter(|object| object.kind() == "method_invocation")?;
    if file.text_of(verify.field("name")?) != "verify" {
        return None;
    }
    let arguments = children(verify.field("arguments")?);
    let arguments: Vec<Node> = arguments.into_iter().filter(Node::is_named).collect();
    let mock = *arguments.first()?;
    let at_once = |mode: &Node| {
        let text = file.text_of(*mode).trim_start_matches("Mockito.");
        AT_ONCE.iter().any(|start| text.starts_with(start))
    };
    if arguments.len() > 2 || !arguments.get(1).is_none_or(at_once) {
        return None;
    }
    let field = file.text_of(mock).trim_start_matches("this.");
    Some((field, file.text_of(call.field("name")?)))
}

/// Whether a library supertype declares the method too, so that a library may call it on the calling thread.
fn from_library(project: &JavaProject, class: &str, method: &str) -> bool {
    let Some(info) = project.index.get(class) else {
        return true;
    };
    let library = !project.sources.contains_key(class) && class != "java.lang.Object";
    if library && info.methods.iter().any(|own| own.name == method) {
        return true;
    }
    info.superclass
        .iter()
        .chain(&info.interfaces)
        .any(|parent| from_library(project, parent, method))
}

/// Whether every call of the method the main sources may make on this class runs apart, and there is one.
fn only_apart(project: &JavaProject, sites: &Sites, class: &str, method: &str) -> bool {
    let declares = project
        .index
        .get(class)
        .is_some_and(|info| info.methods.iter().any(|own| own.name == method));
    let related = |owner: &str| project.index.is_subtype(owner, class) || project.index.is_subtype(class, owner);
    let mut calls = sites
        .by_name
        .get(method)
        .into_iter()
        .flatten()
        .filter(|site| site.owner.as_deref().is_none_or(related))
        .peekable();
    let own = declares && project.sources.contains_key(class) && !from_library(project, class, method);
    own && calls.peek().is_some() && calls.all(|site| site.apart)
}

impl UnawaitedAsyncVerificationInTest {
    fn check_file(&self, file: &SourceFile, project: &JavaProject, out: &mut Vec<Finding>) {
        let roots = project.request.paths("--main-roots");
        let is_test = |path: &str| {
            if roots.is_empty() {
                is_test_source(path)
            } else {
                !super::helpers::under_any(path, &roots)
            }
        };
        let signals = SIGNALS.iter().any(|mark| file.text.contains(mark));
        if signals || !is_test(&file.path) || !file.text.contains("verify(") || !file.text.contains("SpringBootTest") {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        let mocks = mocks(&resolver);
        if mocks.is_empty() {
            return;
        }
        let methods = declared(file);
        walk(file.tree.root_node(), |call| {
            let Some((class, method)) = verified(file, &mocks, call) else {
                return;
            };
            let Some(test) = ancestor(call, "method_declaration") else {
                return;
            };
            let runs = annotated(file, test, &TESTS) && in_context_test(file, call);
            if !runs || may_wait(&resolver, &methods, test) || base_may_wait(project, &resolver, test) {
                return;
            }
            let read = self.read.get_or_init(|| read(project, &is_test));
            if !read.replaced && !read.sites.inline && only_apart(project, &read.sites, class, method) {
                report(out, file, call, ID, message(class, method));
            }
        });
    }
}

/// The class of the mock and the method a call verifies at once.
fn verified<'f>(file: &'f SourceFile, mocks: &'f HashMap<String, String>, call: Node) -> Option<(&'f str, &'f str)> {
    if call.kind() != "method_invocation" {
        return None;
    }
    let (field, method) = verification(file, call)?;
    Some((mocks.get(field)?, method))
}

fn message(class: &str, method: &str) -> String {
    let simple = class.rsplit(['.', '/', '$']).next().unwrap_or(class);
    format!(
        "The code under test calls {simple}.{method} only from work it hands to another thread, and this \
         verify does not wait for it: it can run before the work does, so the test fails by timing, and \
         never() passes without checking anything. Wait with verify(mock, timeout(..)), or with after(..) \
         for never()."
    )
}

impl FileRule for UnawaitedAsyncVerificationInTest {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        if let Some(project) = project.downcast_ref::<JavaProject>() {
            self.check_file(file, project, out);
        }
    }
}
