//! Error Prone checks the engine ports, held to the rows of the real tool. Each file in
//! `fixtures/errorprone-port-rows/kiln` was compiled with Error Prone 2.50.0 and NullAway 0.14.2
//! (`-XepDisableAllChecks`, the checks below enabled, `-XepOpt:NullAway:AnnotatedPackages=kiln`); a test lists
//! every row of its checks on its file: line, check and the first fix as Error Prone prints it.
use std::path::Path;
use std::process::Command;

type Row = (u64, String, String);

/// The engine's rows of `checks` on `file` of the fixture: line, check and the "Did you mean" line, if any.
fn rows(file: &str, checks: &[&str]) -> Vec<Row> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-port-rows/kiln");
    let source = folder.join(file);
    let stem = std::env::temp_dir().join(format!("nitpicker-port-rows-{}-{file}", std::process::id()));
    let (list, out) = (stem.with_extension("txt"), stem.with_extension("json"));
    std::fs::write(&list, format!("{}\n", source.display())).expect("list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg("--files")
        .arg(&list)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out);
    command.status().expect("engine runs");
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = (std::fs::remove_file(&out), std::fs::remove_file(&list));
    let mut found: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| checks.iter().any(|check| finding["rule"] == *check))
        .map(|finding| {
            let message = finding["message"].as_str().expect("message");
            let fix = message
                .lines()
                .map(str::trim)
                .find(|line| line.starts_with("Did you mean"))
                .unwrap_or_default();
            let check = finding["rule"].as_str().expect("rule").to_string();
            (finding["line"].as_u64().expect("line"), check, fix.to_string())
        })
        .collect();
    found.sort();
    found
}

fn wanted(rows: &[(u64, &str, &str)]) -> Vec<Row> {
    rows.iter()
        .map(|(line, check, fix)| (*line, check.to_string(), fix.to_string()))
        .collect()
}

/// A `null` arm of a conditional that is itself an arm of another conditional is unboxed only when that outer
/// conditional is primitive: Error Prone takes the outer conditional's type as the target, not the place the outer one
/// stands in. `fixed ? boxed : live ? boxed() : null` and `auto ? boxed() : (sync ? (int) size : null)` are `Integer`,
/// even returned from an `int` method; `auto ? 1 : (sync ? (int) size : null)` is `int` and still reported.
#[test]
fn null_ternary_reports_an_inner_null_arm_only_where_the_outer_conditional_is_primitive() {
    let expected = wanted(&[(30, "NullTernary", ""), (35, "NullTernary", "")]);
    assert_eq!(rows("Gauges.java", &["NullTernary"]), expected);
}

/// `new Source<>() { .. }` takes its type arguments from where it stands, a field's type or a generic method's
/// parameter, so its `load(Slot)` implements `load(K)`: MissingOverride as with explicit type arguments, and no
/// EffectivelyPrivate. A method no supertype declares is still effectively private, and one with `@Override` clean.
#[test]
fn methods_of_a_diamond_anonymous_class_override_the_inferred_supertype() {
    let expected = wanted(&[
        (
            19,
            "MissingOverride",
            "Did you mean '@Override public List<String> load(Slot slot) {'?",
        ),
        (
            25,
            "MissingOverride",
            "Did you mean '@Override public String load(Slot slot) {'?",
        ),
        (
            36,
            "MissingOverride",
            "Did you mean '@Override public Integer load(Slot slot) {'?",
        ),
        (40, "EffectivelyPrivate", "Did you mean 'String extra(Slot slot) {'?"),
    ]);
    assert_eq!(rows("Feeds.java", &["MissingOverride", "EffectivelyPrivate"]), expected);
}

/// The same holds when the supertype is an interface, which has no constructor to infer through: `new Sink<>() { .. }`
/// assigned to a field or a local, returned, or passed to a generic method whose other argument decides the type, and
/// `new Comparator<>() { .. }` in a field or passed to `Collections.sort`, implement the inferred methods.
#[test]
fn methods_of_a_diamond_anonymous_class_override_an_inferred_interface() {
    let take = "Did you mean '@Override public Integer take(String input) {'?";
    let compare = "Did you mean '@Override public int compare(String left, String right) {'?";
    let expected = wanted(&[
        (13, "MissingOverride", take),
        (19, "MissingOverride", compare),
        (
            26,
            "MissingOverride",
            "Did you mean '@Override public String take(Integer input) {'?",
        ),
        (34, "MissingOverride", take),
        (49, "MissingOverride", compare),
        (54, "MissingOverride", take),
    ]);
    assert_eq!(
        rows("Spouts.java", &["MissingOverride", "EffectivelyPrivate"]),
        expected
    );
}

/// A boxed constant or local written only into a field or parameter of the same wrapper type does not need the box:
/// Error Prone does not count the value of an assignment to a wrapper-typed variable as a use. Passed to a wrapper
/// parameter, added to a list, written into an `Object` field or into an element of a wrapper array, it still does.
#[test]
fn unnecessary_boxed_variable_ignores_writes_into_variables_of_the_same_wrapper() {
    let expected = wanted(&[
        (
            7,
            "UnnecessaryBoxedVariable",
            "Did you mean 'private static final int DEFAULT_HEIGHT = 40;'?",
        ),
        (
            23,
            "UnnecessaryBoxedVariable",
            "Did you mean 'long code = Long.parseLong(text);'?",
        ),
        (
            53,
            "UnnecessaryBoxedVariable",
            "Did you mean 'long parsed = Long.parseLong(text);'?",
        ),
        (
            64,
            "UnnecessaryBoxedVariable",
            "Did you mean 'long code = Long.parseLong(text);'?",
        ),
    ]);
    assert_eq!(rows("Pallets.java", &["UnnecessaryBoxedVariable"]), expected);
}

/// A local that holds the pieces of a split and has the name of a field: only the uses of the local decide the fix,
/// not reads of the field before the local or through `this`.
#[test]
fn string_splitter_reports_a_local_named_like_a_field() {
    let expected = wanted(&[
        (
            12,
            "StringSplitter",
            "Did you mean 'Iterable<String> parts = Splitter.on(',').split(this.parts);'?",
        ),
        (
            22,
            "StringSplitter",
            "Did you mean 'for (String range : Splitter.on(',').split(parts)) {'?",
        ),
        (
            23,
            "StringSplitter",
            "Did you mean 'List<String> parts = Splitter.on('-').splitToList(range);'?",
        ),
        (
            32,
            "StringSplitter",
            "Did you mean 'List<String> items = Splitter.on(';').splitToList(parts);'?",
        ),
    ]);
    assert_eq!(rows("Cells.java", &["StringSplitter"]), expected);
}

/// `TRUE` and `FALSE` imported statically from `Boolean` are the constants as much as `Boolean.TRUE` is; a parameter
/// named `TRUE` hides the import and is not reported, nor is `TRUE.hashCode()`.
#[test]
fn boolean_literal_reports_statically_imported_constants() {
    let expected = wanted(&[
        (
            10,
            "BooleanLiteral",
            "Did you mean 'return values.stream().anyMatch(value -> \"true\".equalsIgnoreCase(value));'?",
        ),
        (14, "BooleanLiteral", "Did you mean 'return false;'?"),
        (18, "BooleanLiteral", "Did you mean 'return \"true\";'?"),
    ]);
    assert_eq!(rows("Flags.java", &["BooleanLiteral"]), expected);
}

/// Writing a field through a value that may be null dereferences it, as a read does: `tray.tag = tag` after
/// `tray = trays.get(key)`, and `trays.get(key).tag = tag`. After `containsKey`, inside a loop over `keySet()` or
/// after a null check NullAway knows the value is there.
#[test]
fn null_away_reports_a_field_write_through_a_nullable_value() {
    let expected = wanted(&[
        (15, "NullAway", ""),
        (21, "NullAway", ""),
        (47, "NullAway", ""),
        (52, "NullAway", ""),
    ]);
    assert_eq!(rows("Racks.java", &["NullAway"]), expected);
}

/// The fix that opens a reader or writer with a charset widens a declared `FileReader` or `FileWriter`, a resource of
/// a `try` included, to the `Reader` or `Writer` it now holds; `Reader` and `var` stay as written.
#[test]
fn default_charset_fix_widens_the_declared_type_of_a_resource() {
    let reader =
        |kind: &str, charset: &str| format!("try ({kind} in = Files.newBufferedReader(file.toPath(), {charset})) {{");
    let both = |kind: &str| {
        format!(
            "Did you mean '{}' or '{}'?",
            reader(kind, "UTF_8"),
            reader(kind, "Charset.defaultCharset()")
        )
    };
    let (widened, kept) = (both("Reader"), both("var"));
    let writer = "Did you mean 'Writer out = Files.newBufferedWriter(file.toPath(), UTF_8);' or \
                  'Writer out = Files.newBufferedWriter(file.toPath(), Charset.defaultCharset());'?";
    let bare = "Did you mean 'return Files.newBufferedReader(file.toPath(), UTF_8).read();' or \
                'return Files.newBufferedReader(file.toPath(), Charset.defaultCharset()).read();'?";
    let expected = wanted(&[
        (11, "DefaultCharset", &widened),
        (17, "DefaultCharset", writer),
        (23, "DefaultCharset", &widened),
        (29, "DefaultCharset", &kept),
        (35, "DefaultCharset", bare),
    ]);
    assert_eq!(rows("Readers.java", &["DefaultCharset"]), expected);
}

/// The rename of a private overload also renames the method reference that picks it by the function's parameters,
/// not the one that picks the public overload, which keeps its name; the rename of a record component renames
/// `spans.spanForQAWindow` read from elsewhere in the class.
#[test]
fn identifier_name_renames_the_reference_to_an_overload_and_a_record_component_read() {
    let expected = wanted(&[
        (18, "IdentifierName", ""),
        (
            22,
            "IdentifierName",
            "Did you mean 'each(Steps::shiftAllToZb, names);'?",
        ),
        (32, "IdentifierName", "Did you mean 'return spans.spanForQaWindow;'?"),
    ]);
    assert_eq!(rows("Steps.java", &["IdentifierName"]), expected);
}
