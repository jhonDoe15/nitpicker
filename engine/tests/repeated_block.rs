use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn project(files: &[(&str, String)]) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("np-block-{}-{number}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    root
}

fn messages(files: &[(&str, String)]) -> Vec<String> {
    let root = project(files);
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).filter(|file| !file.ends_with(".json")).collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--rules", "repeated-block", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .output()
        .expect("engine");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(root.join("out.json")).expect("report");
    let _ = std::fs::remove_dir_all(&root);
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let found = report["findings"].as_array().expect("findings").iter();
    let told = |it: &serde_json::Value| {
        let (file, message) = (it["file"].as_str().expect("file"), it["message"].as_str().expect("message"));
        format!("{file}:{} {message}", it["line"])
    };
    found.map(told).collect()
}

fn places(files: &[(&str, String)]) -> Vec<String> {
    messages(files).iter().map(|told| told.split(' ').next().expect("place").to_string()).collect()
}

fn script(name: &str, block: &str) -> String {
    format!("export function {name}(data, page, store, notify) {{\n  store.open('{name}');\n{block}\n}}\n")
}

fn in_scripts(block: &str) -> Vec<String> {
    places(&[
        ("src/orders.ts", script("orders", block)),
        ("src/people.ts", script("people", block)),
        ("src/rooms.ts", script("rooms", block)),
    ])
}

fn java(name: &str, block: &str) -> String {
    format!(
        "package shop;\n\nclass {name} {{\n  Object read(Request request, Store store) {{\n    store.open(\"{name}\");\n{block}\n  }}\n}}\n"
    )
}

fn in_classes(block: &str) -> Vec<String> {
    places(&[
        ("src/main/java/shop/Orders.java", java("Orders", block)),
        ("src/main/java/shop/People.java", java("People", block)),
        ("src/main/java/shop/Rooms.java", java("Rooms", block)),
    ])
}

const SCRIPTS: [&str; 3] = ["src/orders.ts:3", "src/people.ts:3", "src/rooms.ts:3"];
const CLASSES: [&str; 3] =
    ["src/main/java/shop/Orders.java:6", "src/main/java/shop/People.java:6", "src/main/java/shop/Rooms.java:6"];
const RESULTS: &str = "  const results = data ?? { rows: [], perPage: 10, page: 1, pages: Math.max(page, 1) };";
const NEVER: [&str; 0] = [];

#[test]
fn a_fallback_written_in_three_files_is_reported_in_each_and_names_the_others() {
    let told = messages(&[
        ("src/orders.ts", script("orders", RESULTS)),
        ("src/people.ts", script("people", RESULTS)),
        ("src/rooms.ts", script("rooms", RESULTS)),
    ]);
    let advice = "Move it into one function and call it from each.";
    let expected = [
        format!("src/orders.ts:3 This line is also written in src/people.ts and src/rooms.ts. {advice}"),
        format!("src/people.ts:3 This line is also written in src/orders.ts and src/rooms.ts. {advice}"),
        format!("src/rooms.ts:3 This line is also written in src/orders.ts and src/people.ts. {advice}"),
    ];
    assert_eq!(told, expected);
}

#[test]
fn many_files_are_counted_after_the_first_three() {
    let block =
        "  if (page.includes(data)) {\n    page.splice(page.indexOf(data), 1);\n  } else {\n    page.push(data);\n  }";
    let files = ["a", "b", "c", "d", "e", "f"].map(|name| (format!("src/{name}.ts"), script(name, block)));
    let named: Vec<(&str, String)> = files.iter().map(|(file, text)| (file.as_str(), text.clone())).collect();
    let told = messages(&named);
    assert_eq!(told.len(), 6);
    assert_eq!(
        told[0],
        "src/a.ts:3 These 5 lines are also written in src/b.ts, src/c.ts, src/d.ts and 2 more files. Move them into one function and call it from each."
    );
}

#[test]
fn an_error_answer_repeated_in_handlers_is_reported() {
    let block = "  try {\n    return store.save(data);\n  } catch (error) {\n    return page.status(error.code || 500).send({ message: error.message });\n  }";
    assert_eq!(in_scripts(block), SCRIPTS);
}

#[test]
fn a_callback_that_toggles_a_value_is_reported() {
    let block = "  const toggle = (value) =>\n    data.includes(value) ? data.filter((held) => held !== value) : [...data, value];";
    assert_eq!(in_scripts(block), SCRIPTS);
}

#[test]
fn layout_comments_and_trailing_commas_do_not_hide_a_copy() {
    let wrapped = "  // nothing loaded yet\n  const results = data ?? {\n    rows: [],\n    perPage: 10,\n    page: 1,\n    pages: Math.max(page, 1),\n  };";
    let found = places(&[
        ("src/orders.ts", script("orders", RESULTS)),
        ("src/people.ts", script("people", wrapped)),
        ("src/rooms.ts", script("rooms", RESULTS)),
    ]);
    assert_eq!(found, ["src/orders.ts:3", "src/people.ts:4", "src/rooms.ts:3"]);
}

#[test]
fn java_blocks_are_reported_like_typescript_ones() {
    let block = "    String size = request.header(\"size\");\n    int limit = size == null || size.isBlank() ? 50 : Integer.parseInt(size.trim());";
    assert_eq!(in_classes(block), CLASSES);
}

#[test]
fn a_java_guard_that_does_work_before_it_leaves_is_reported() {
    let block = "    if (!store.allows(request.user(), request.path())) {\n      store.audit(request.user(), request.path());\n      throw new Denied(request.path());\n    }";
    assert_eq!(in_classes(block), CLASSES);
}

#[test]
fn setup_around_a_block_is_not_part_of_it() {
    let block = "  const team = useTeam();\n  if (!team) {\n    return undefined;\n  }\n  const results = data ?? { rows: [], perPage: 10, page: 1, pages: Math.max(page, 1) };\n  console.info('read', results);\n  return results;";
    assert_eq!(in_scripts(block), ["src/orders.ts:7", "src/people.ts:7", "src/rooms.ts:7"]);
}

#[test]
fn two_files_are_not_enough() {
    let found = places(&[("src/orders.ts", script("orders", RESULTS)), ("src/people.ts", script("people", RESULTS))]);
    assert_eq!(found, NEVER);
}

#[test]
fn three_copies_in_two_files_are_not_enough() {
    let twice = format!("{}{}", script("orders", RESULTS), script("archived", RESULTS));
    let found = places(&[("src/orders.ts", twice), ("src/people.ts", script("people", RESULTS))]);
    assert_eq!(found, NEVER);
}

#[test]
fn setup_statements_alone_are_not_logic_to_share() {
    let hooks = "  const { t } = useTranslation();\n  const { toast } = useToast();\n  const { revalidate } = useRevalidator();\n  const [open, setOpen] = useState(false);";
    let guard = "  if (!data || !page.rows || !store.team || !store.team.members) {\n    throw new Error('The orders, the page and the team of the store are required here');\n  }";
    let log =
        "  console.info('read', data.rows.length, page.rows.length, store.team.members.length, store.open.length, 1);";
    for block in [hooks, guard, log] {
        assert_eq!(in_scripts(block), NEVER, "{block}");
    }
}

#[test]
fn a_single_call_that_only_shows_a_message_is_already_the_shared_form() {
    let block = "  notify({\n    type: 'error',\n    title: page.t('orders.failed'),\n    message: page.t('orders.retry'),\n    duration: 5000,\n    closable: true,\n  });";
    assert_eq!(in_scripts(block), NEVER);
}

#[test]
fn a_builder_that_only_takes_names_and_literals_is_already_the_shared_form() {
    let block = "    Mail mail = Mail.builder().from(request.sender()).to(request.target()).kind(\"plain\").retries(3).build();";
    assert_eq!(in_classes(block), NEVER);
}

#[test]
fn a_short_expression_is_a_coincidence() {
    assert_eq!(in_scripts("  const x = (data.left + data.right) / 2;\n  const y = page.top + 1;"), NEVER);
}

#[test]
fn a_block_large_enough_for_the_clone_check_is_left_to_it() {
    let block = "  const open = data.filter((row) => row.state === 'open' && !row.archived);\n  const sorted = open.toSorted((left, right) => right.total - left.total);\n  const shown = sorted.slice(0, page.limit).map((row) => row.id);\n  store.keep(shown, sorted.length > page.limit);\n  store.close(shown.length);\n  return { shown, more: sorted.length > page.limit };";
    assert_eq!(in_scripts(block), NEVER);
}

#[test]
fn renamed_copies_are_left_to_the_near_copy_check() {
    let found = places(&[
        ("src/orders.ts", script("orders", RESULTS)),
        ("src/people.ts", script("people", &RESULTS.replace("results", "people"))),
        ("src/rooms.ts", script("rooms", &RESULTS.replace("results", "rooms"))),
    ]);
    assert_eq!(found, NEVER);
}

#[test]
fn the_same_words_with_other_meanings_are_not_copies() {
    let own = |name: &str| {
        let block =
            "  const total = round(data.price * page.count) + round(data.fee ?? 0) - store.discount(data, page);";
        format!("import {{ round }} from './{name}/money';\n{}", script(name, block))
    };
    let found =
        places(&[("src/orders.ts", own("orders")), ("src/people.ts", own("people")), ("src/rooms.ts", own("rooms"))]);
    assert_eq!(found, NEVER);
}

#[test]
fn a_name_imported_from_one_module_is_the_same_name_in_every_folder() {
    let own = |name: &str, path: &str| {
        let block =
            "  const total = round(data.price * page.count) + round(data.fee ?? 0) - store.discount(data, page);";
        format!("import {{ round }} from '{path}';\n{}", script(name, block))
    };
    let found = places(&[
        ("src/orders.ts", own("orders", "./money")),
        ("src/people/list.ts", own("people", "../money")),
        ("src/rooms/list.ts", own("rooms", "../money")),
    ]);
    assert_eq!(found, ["src/orders.ts:4", "src/people/list.ts:4", "src/rooms/list.ts:4"]);
}

#[test]
fn copies_in_separate_packages_tests_and_generated_files_are_not_counted() {
    let shared = script("shared", RESULTS);
    let packages = [
        ("one/package.json", "{}".to_string()),
        ("one/a.ts", shared.clone()),
        ("two/package.json", "{}".to_string()),
        ("two/a.ts", shared.clone()),
        ("three/package.json", "{}".to_string()),
        ("three/a.ts", shared.clone()),
    ];
    assert_eq!(places(&packages), NEVER);
    let others = [
        ("src/a.ts", shared.clone()),
        ("src/b.ts", shared.clone()),
        ("src/c.test.ts", shared.clone()),
        ("src/d.stories.ts", shared.clone()),
        ("src/e.ts", format!("// @generated by the client builder\n{shared}")),
    ];
    assert_eq!(places(&others), NEVER);
}

#[test]
fn only_the_longest_of_overlapping_blocks_is_reported() {
    let block = format!("{RESULTS}\n  store.keep(results.rows.filter((row) => row.open), page + 1);");
    assert_eq!(in_scripts(&block), SCRIPTS);
}

#[test]
fn statements_outside_a_function_are_configuration() {
    let text = format!("const data = undefined;\nconst page = 1;\n{}\nexport default results;\n", RESULTS.trim());
    assert_eq!(places(&[("src/a.ts", text.clone()), ("src/b.ts", text.clone()), ("src/c.ts", text)]), NEVER);
}

#[test]
fn a_realistic_module_reports_only_the_repeated_step() {
    let module = |name: &str, own: &str| {
        format!(
            "import {{ api }} from './api';\n\nexport async function {name}(input, page, store) {{\n  const session = await store.session();\n  if (!session) {{\n    throw new Error('Sign in first');\n  }}\n  const data = await api.{name}(input, session.id);\n  {own}\n  const results = data ?? {{ rows: [], perPage: 10, page: 1, pages: Math.max(page, 1) }};\n  store.show('{name}', results);\n  return results;\n}}\n"
        )
    };
    let found = places(&[
        ("src/orders.ts", module("orders", "store.badge(data?.rows.filter((row) => row.late).length ?? 0);")),
        ("src/people.ts", module("people", "store.sort(input.by === 'name' ? 'asc' : 'desc');")),
        ("src/rooms.ts", module("rooms", "for (const row of data?.rows ?? []) store.price(row.id, row.beds * 40);")),
    ]);
    assert_eq!(found, ["src/orders.ts:10", "src/people.ts:10", "src/rooms.ts:10"]);
}
