//! The macro shapes `RustTree` reads: `select!` branches, format string captures, `tracing`
//! fields and `#[instrument]` options, each node at its line and column in the file.
use super::file;
use crate::rust::tree::RustTree;

const CAPTURE: Option<&str> = Some("capture");

/// The ids of the nodes of a kind, in document order.
fn all(tree: &RustTree, kind: &str) -> Vec<u32> {
    (0..tree.nodes.len() as u32)
        .filter(|id| tree.kind(*id) == kind)
        .collect()
}

/// The line and column of a node.
fn at(tree: &RustTree, text: &str, id: u32) -> (usize, usize) {
    tree.place(text, tree.nodes[id as usize].start)
}

/// Each format string capture with its line and column.
fn captures<'t>(tree: &RustTree, text: &'t str) -> Vec<(&'t str, (usize, usize))> {
    let found = all(tree, "identifier").into_iter();
    let found = found.filter(|id| tree.nodes[*id as usize].field == CAPTURE);
    found.map(|id| (tree.source(text, id), at(tree, text, id))).collect()
}

/// A shaped node as `field[marks](parts)` or `branch[marks](parts)`, any other node as its text.
fn outline(tree: &RustTree, text: &str, id: u32) -> String {
    let label = match tree.kind(id) {
        "macro_field" => "field",
        "select_branch" => "branch",
        _ => return tree.source(text, id).to_string(),
    };
    let marks = Some(tree.marks(id)).filter(|marks| !marks.is_empty());
    let marks = marks.map(|marks| format!("[{marks}]")).unwrap_or_default();
    let parts = tree.children(id).iter().map(|kid| outline(tree, text, *kid));
    let parts: Vec<String> = parts.collect();
    format!("{label}{marks}({})", parts.join(" "))
}

/// The outlines of the parts of each token tree of a kind of owner, in document order.
fn trees(tree: &RustTree, text: &str, owner: &str) -> Vec<Vec<String>> {
    let held = |id: &u32| tree.parent(*id).is_some_and(|up| tree.kind(up) == owner);
    let outlines = |id: u32| -> Vec<String> {
        tree.children(id)
            .iter()
            .map(|part| outline(tree, text, *part))
            .collect()
    };
    all(tree, "token_tree").into_iter().filter(held).map(outlines).collect()
}

const SELECT: &str = "async fn f() {
    tokio::select! {
        biased;
        Some(v) = rx.recv(), if open => println!(\"{v}\"),
        _ = sleep(d) => { handle(format!(\"{n:>w$}\")) }
        else => done(),
    }
}
";

#[test]
fn select_branches_hold_their_pattern_future_guard_and_handler() {
    let source = file(SELECT);
    let tree = RustTree::of(&source);
    let branches = all(&tree, "select_branch");
    let part = |id: &u32, field: &str| tree.field(*id, field).map(|part| tree.source(SELECT, part));
    let parts = |field: &str| branches.iter().map(|id| part(id, field)).collect::<Vec<_>>();
    assert_eq!(parts("pattern"), [Some("Some(v)"), Some("_"), None]);
    assert_eq!(parts("future"), [Some("rx.recv()"), Some("sleep(d)"), None]);
    assert_eq!(parts("condition"), [Some("open"), None, None]);
    let handlers = ["println!(\"{v}\")", "{ handle(format!(\"{n:>w$}\")) }", "done()"];
    assert_eq!(parts("value"), handlers.map(Some));
    let marks: Vec<&str> = branches.iter().map(|id| tree.marks(*id)).collect();
    assert_eq!(marks, ["", "", "else"]);
    let holder = tree.parent(branches[0]).expect("token tree");
    assert_eq!((tree.kind(holder), tree.marks(holder)), ("token_tree", "biased"));
    let pattern = tree.field(branches[0], "pattern").expect("pattern");
    assert_eq!(tree.kind(pattern), "match_pattern");
    assert_eq!(tree.kind(tree.children(pattern)[0]), "tuple_struct_pattern");
    let future = tree.field(branches[0], "future").expect("future");
    assert_eq!(
        (tree.kind(future), at(&tree, SELECT, future)),
        ("call_expression", (4, 19))
    );
    assert_eq!(at(&tree, SELECT, branches[2]), (6, 9));
    let read = [("v", (4, 52)), ("n", (5, 44)), ("w", (5, 47))];
    assert_eq!(captures(&tree, SELECT), read);
}

const FORMAT: &str = "fn f(out: &mut String) {
    println!(\"{name} {0} {{skip}} {x:>width$} {:1$} {}\", a, x = 1);
    write!(out, \"{y}\");
    assert_eq!(a, b, \"{z}\");
}
";

#[test]
fn format_strings_read_their_captured_locals_but_not_named_arguments() {
    let source = file(FORMAT);
    let tree = RustTree::of(&source);
    let read = [("name", (2, 16)), ("width", (2, 39)), ("y", (3, 19)), ("z", (4, 24))];
    assert_eq!(captures(&tree, FORMAT), read);
    let parts = trees(&tree, FORMAT, "macro_invocation");
    assert_eq!(parts[0][1..], ["a", "field[=](x 1)"]);
    let named = all(&tree, "macro_field")[0];
    let name = tree.field(named, "name").expect("name");
    assert_eq!(
        (tree.kind(name), at(&tree, FORMAT, name)),
        ("field_identifier", (2, 61))
    );
    assert!(all(&tree, "assignment_expression").is_empty());
}

const TRACING: &str = "fn f() {
    info!(target: \"app\", user.id = %id, ?req, count = 2, \"done {elapsed}\");
    tracing::info_span!(\"{skipped}\", a = b,);
}
";

#[test]
fn tracing_fields_hold_names_that_are_not_reads_and_values_that_are() {
    let source = file(TRACING);
    let tree = RustTree::of(&source);
    let event = [
        "field[:](target \"app\")",
        "field[= %](user.id id)",
        "field[?](req)",
        "field[=](count 2)",
        "\"done {elapsed}\"",
    ];
    let span = ["\"{skipped}\"", "field[=](a b)"];
    assert_eq!(
        trees(&tree, TRACING, "macro_invocation"),
        [event.to_vec(), span.to_vec()]
    );
    assert_eq!(captures(&tree, TRACING), [("elapsed", (2, 65))]);
    let display = all(&tree, "macro_field")[1];
    let value = tree.field(display, "value").expect("value");
    assert_eq!((tree.kind(value), at(&tree, TRACING, value)), ("identifier", (2, 37)));
    assert!(all(&tree, "assignment_expression").is_empty());
}

const INSTRUMENT: &str = "#[tracing::instrument(skip(self, pw), fields(user = %name, empty), ret, \
                          err(Display), level = \"debug\")]
fn f(&self) {}
";

#[test]
fn instrument_options_nest_and_their_values_are_reads() {
    let source = file(INSTRUMENT);
    let tree = RustTree::of(&source);
    let options = [
        "field(skip field(self) field(pw))",
        "field(fields field[= %](user name) field(empty))",
        "field(ret)",
        "field(err field(Display))",
        "field[=](level \"debug\")",
    ];
    assert_eq!(trees(&tree, INSTRUMENT, "attribute"), [options.to_vec()]);
    let reads = all(&tree, "identifier").into_iter().map(|id| at(&tree, INSTRUMENT, id));
    let reads: Vec<(usize, usize)> = reads.collect();
    assert_eq!(reads, [(1, 3), (1, 12), (1, 54), (2, 4)]);
}

const LISTS: &str = "async fn f() {
    tokio::try_join!(a(), b(x));
    sqlx::query_as!(Row, \"SELECT id FROM t WHERE x = {x}\", x);
}
";

#[test]
fn join_and_query_arguments_stay_the_expression_lists_they_were() {
    let source = file(LISTS);
    let tree = RustTree::of(&source);
    let query = vec!["Row", "\"SELECT id FROM t WHERE x = {x}\"", "x"];
    assert_eq!(trees(&tree, LISTS, "macro_invocation"), [vec!["a()", "b(x)"], query]);
    assert!(captures(&tree, LISTS).is_empty());
}

const BIASED: &str = "async fn f() {
    tokio::join!(biased; a(), b(format!(\"{n}\")));
    tokio::try_join!(biased; c());
    join!(biased; d e);
}
";

#[test]
fn biased_join_holds_its_futures_and_is_marked_biased() {
    let source = file(BIASED);
    let tree = RustTree::of(&source);
    let held = |id: &u32| tree.parent(*id).is_some_and(|up| tree.kind(up) == "macro_invocation");
    let holders: Vec<u32> = all(&tree, "token_tree").into_iter().filter(held).collect();
    let marks: Vec<&str> = holders.iter().map(|id| tree.marks(*id)).collect();
    assert_eq!(marks, ["biased", "", "biased", ""]);
    let parts = trees(&tree, BIASED, "macro_invocation");
    let futures = [vec!["a()", "b(format!(\"{n}\"))"], vec!["\"{n}\""], vec!["c()"]];
    assert_eq!(parts[..3], futures);
    let first = tree.children(holders[0])[0];
    assert_eq!(
        (tree.kind(first), at(&tree, BIASED, first)),
        ("call_expression", (2, 26))
    );
    assert_eq!(captures(&tree, BIASED), [("n", (2, 43))]);
    assert!(
        all(&tree, "call_expression")
            .iter()
            .all(|id| tree.source(BIASED, *id) != "d")
    );
}

const MALFORMED: &str = "fn f() {
    tokio::select! { Some(v) = => x, }
    tokio::select! { v if c = f => x }
    tokio::select! { v = a; b => x }
    tokio::select! { a b => x }
    tokio::select! { x }
    info!(= 1);
    format!(\"{open\", a);
    println!(\"{}\", x = );
}
#[instrument(skip(,))]
fn g() {}
#[instrument(level b)]
fn h() {}
";

#[test]
fn malformed_macros_keep_their_tokens_and_report_nothing() {
    let source = file(MALFORMED);
    let tree = RustTree::of(&source);
    assert!(all(&tree, "select_branch").is_empty());
    assert!(all(&tree, "macro_field").is_empty());
    assert!(captures(&tree, MALFORMED).is_empty());
    for rule in crate::rust::rules::all() {
        let found = crate::rust::rules::lines(rule.as_ref(), "src/a.rs", MALFORMED);
        assert!(found.is_empty(), "{}", rule.id());
    }
}
