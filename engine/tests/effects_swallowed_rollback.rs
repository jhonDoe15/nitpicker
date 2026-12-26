//! `SwallowedRollback` (#5931): a failure that has already marked the transaction for rollback is caught inside it,
//! so the commit fails. Every line of the cases that ends in `// reported` is one finding, and no other line is.
//! The cases are compiled by the test. Each of them was also run on Spring Boot 3.4 with Hibernate and H2: the
//! methods of `Reported` end in a failed commit, the methods of `Silent` do not.
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const REPORTED: &str = "// reported";

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn sources(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/swallowed_rollback")
        .join(folder);
    let files = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect()
}

fn report() -> Vec<Value> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-swallowed-rollback");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("work folder");
    let (stubs, cases) = (root.join("stubs"), root.join("cases"));
    run(Command::new("javac")
        .args(["-proc:none", "-d"])
        .arg(&stubs)
        .args(sources("stubs")));
    run(Command::new("javac")
        .args(["-g", "-proc:none", "-cp"])
        .arg(&stubs)
        .arg("-d")
        .arg(&cases)
        .args(sources("cases")));
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    let text = format!("main {}\nclasspath {}\n", cases.display(), stubs.display());
    std::fs::write(&input, text).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    run(engine
        .args(["effects", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let violations = report["violations"].as_array().expect("rows").iter();
    violations
        .filter(|row| row["rule"] == "SwallowedRollback")
        .cloned()
        .collect()
}

fn rows() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(report)
}

/// The rows of a method, which the tests name as `Class.method`.
fn of(method: &str) -> Vec<&'static Value> {
    rows().iter().filter(|row| row["method"] == method).collect()
}

fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_string();
    words.fold(first, |text, word| text + &word[..1].to_uppercase() + &word[1..])
}

/// Whether a file of the cases declares the method, so that a silent case cannot pass because its name is wrong.
fn declared(class: &str, name: &str) -> bool {
    let file = sources("cases")
        .into_iter()
        .find(|file| file.ends_with(format!("{class}.java")))
        .expect("class");
    std::fs::read_to_string(file)
        .expect("case")
        .contains(&format!(" {name}("))
}

/// One test per method of a class of the cases, with the number of findings in it.
macro_rules! cases {
    ($module:ident, $class:literal, $count:literal: $($name:ident)*) => {
        mod $module {
            $(#[test]
            fn $name() {
                let name = super::camel(stringify!($name));
                assert!(super::declared($class, &name), "no case {name}");
                let method = format!("{}.{name}", $class);
                let found = super::of(&method);
                assert_eq!(found.len(), $count, "{method}: {found:?}");
            })*
        }
    };
}

cases!(reported, "Reported", 1:
    loop_that_skips_bad_items answer_instead_of_failure fallback_for_missing_row duplicate_read_again
    repository_save_in_loop update_query_of_repository entity_manager_flush retry_in_the_same_transaction
    read_only_transaction no_rollback_for_on_the_outer_method no_rollback_for_around_repository own_new_transaction
    supports_joins mandatory_joins checked_exception_with_rollback_for plain_sql_in_the_inner_method
    remote_call_in_the_inner_method annotation_on_the_implementation annotation_on_the_interface
    annotation_on_the_base_class inherited_method_of_the_base_class composed_annotation jakarta_annotation
    through_plain_bean own_method_that_saves own_proxy check_quietly catch_in_helper_that_runs_the_work
    catch_in_for_each transaction_template wrapped_then_swallowed swallowed_on_one_branch later_failure_is_unrelated
    several_calls_one_catch
);
cases!(reported_more, "ReportedMore", 1:
    one_handler_for_two_exceptions two_handlers_that_go_on second_handler_goes_on empty_result_through_a_proxy
    flush_of_a_sequence_id last_attempt_throws default_template_joins
);
cases!(reported_twice, "Reported", 2: two_catches);
cases!(reported_by_class, "ReportedByClass", 1: errors_in_the_answer cleaned_up_and_ignored);
cases!(reported_in_kotlin, "KotlinResults", 1: logged_result);
cases!(reported_in_a_helper_bean, "Attempts", 1: try_check);
cases!(reported_in_realistic_import, "CatalogImport", 1: import_all add_or_log);
cases!(reported_in_realistic_service, "Reservations", 1: reserve reserve_once describe);

cases!(silent, "Silent", 0:
    no_transaction_around transaction_suspended transaction_only_if_the_caller_has_one
    catch_in_another_bean_without_transaction inner_has_its_own_transaction inner_has_a_savepoint
    inner_suspends_the_transaction method_annotation_wins_over_the_class repository_method_has_its_own_transaction
    template_has_its_own_transaction exception_excluded_from_rollback checked_exception_does_not_roll_back
    catch_of_another_exception inner_only_reads thrown_after_the_inner_call_returned plain_method_of_another_bean
    own_method_without_the_proxy object_made_by_hand final_method one_implementation_without_transaction
    plain_sql_without_a_proxy no_result_does_not_mark thrown_again thrown_as_another_exception
    helper_that_always_throws helper_that_passes_the_failure_on all_failures_thrown_at_the_end
    last_failure_thrown_at_the_end rolled_back_on_purpose callback_rolled_back_on_purpose asynchronous_method
    on_another_thread
);
cases!(silent_boundaries, "SilentBoundaries", 0:
    another_store bean_that_runs_work_apart injected_template_for_new_transactions
    jakarta_method_with_its_own_transaction another_transaction_manager
    inherited_from_a_class_without_the_annotation annotation_on_a_private_method hidden after_the_commit
);
cases!(silent_failures, "SilentFailures", 0:
    broad_catch_of_an_excluded_exception broad_catch_of_a_checked_exception
    broad_catch_around_a_method_that_handles_its_failure broad_catch_of_no_result empty_result_without_a_proxy
    persistence_exception_of_a_repository spring_exception_of_an_entity_manager save_that_inserts_at_the_commit
    save_of_a_loaded_row first_handler_throws_on caller_of_a_helper_bean_throws caller_of_a_private_helper_throws
    valid flag_thrown_at_the_end
);
cases!(silent_in_kotlin, "KotlinResults", 0: result_thrown_on);
cases!(silent_in_a_helper_bean, "Attempts", 0: try_alone try_or_tell or_null or_fail);
cases!(silent_in_realistic_import, "CatalogImport", 0: import_each import_strictly reprice tell);
cases!(silent_in_realistic_service, "Reservations", 0: reserve_apart reserve_with_retries confirm);

#[test]
fn each_finding_is_at_the_first_call_that_marks_the_transaction_and_nowhere_else() {
    let marked = |file: PathBuf| {
        let name = file.file_name().expect("name").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&file).expect("case");
        let lines = text.lines().enumerate().filter(|(_, line)| line.ends_with(REPORTED));
        lines.map(|(at, _)| (name.clone(), at as u64 + 1)).collect::<Vec<_>>()
    };
    let expected: BTreeSet<_> = sources("cases").into_iter().flat_map(marked).collect();
    let place = |row: &Value| {
        (
            row["fileName"].as_str().unwrap_or("").to_string(),
            row["line"].as_u64().unwrap_or(0),
        )
    };
    let found: Vec<_> = rows().iter().map(place).collect();
    assert_eq!(found.iter().cloned().collect::<BTreeSet<_>>(), expected);
    assert_eq!(found.len(), expected.len(), "a line is reported once: {found:?}");
}

/// What the message is made of: the transaction, the method that opened it, the calls down to the one whose proxy
/// marks it, and the exception the catch names.
fn facts(method: &str) -> [Value; 4] {
    let found = of(method);
    let [row] = found[..] else {
        panic!("{method}: {found:?}")
    };
    ["scope", "transaction", "path", "caught"].map(|key| row[key].clone())
}

#[test]
fn a_row_names_the_transaction_the_call_and_the_caught_exception() {
    let expected = |method: &str, path: &[&str], caught: &str| {
        [json!("@Transactional"), json!(method), json!(path), json!(caught)]
    };
    let own = |name: &str, path: &[&str], caught: &str| {
        let method = format!("Reported.{name}");
        assert_eq!(facts(&method), expected(&method, path, caught));
    };
    own("loopThatSkipsBadItems", &["Catalog.add()"], "Exception");
    own("severalCallsOneCatch", &["Catalog.check()"], "Exception");
    own("repositorySaveInLoop", &["Items.save()"], "Exception");
    own(
        "duplicateReadAgain",
        &["Items.saveAndFlush()"],
        "DataIntegrityViolationException",
    );
    own("entityManagerFlush", &["EntityManager.persist()"], "RuntimeException");
}

/// The first handler that goes on after a failure of the call is the one that is named.
#[test]
fn a_row_names_the_handler_that_goes_on() {
    let caught = |name: &str| facts(&format!("ReportedMore.{name}"))[3].clone();
    assert_eq!(
        caught("oneHandlerForTwoExceptions"),
        "InvalidItem | IllegalStateException"
    );
    assert_eq!(caught("twoHandlersThatGoOn"), "InvalidItem");
    assert_eq!(caught("secondHandlerGoesOn"), "DataAccessException");
}

#[test]
fn a_method_that_only_supports_a_transaction_names_the_one_that_opened_it() {
    let method = "ReportedMore.Supporting.checkQuietly";
    assert_eq!(facts(method)[1], "ReportedMore.supportingMethodInsideATransaction");
}

#[test]
fn the_path_goes_on_to_the_call_whose_proxy_marks_the_transaction() {
    let path = |method: &str| facts(method)[2].clone();
    assert_eq!(
        path("Reported.throughPlainBean"),
        json!(["Attempts.forward()", "Catalog.check()"])
    );
    assert_eq!(
        path("Reported.ownMethodThatSaves"),
        json!(["Reported.saveOwn()", "Items.save()"])
    );
    assert_eq!(
        path("ReportedMore.defaultTemplateJoins"),
        json!(["TransactionTemplate.executeWithoutResult()"])
    );
    assert_eq!(
        path("Reported.noRollbackForAroundRepository"),
        json!(["Catalog.addSoftly()", "Items.save()"])
    );
}

#[test]
fn a_catch_in_a_helper_names_the_method_that_opened_the_transaction() {
    let transaction = |method: &str| facts(method)[1].clone();
    assert_eq!(transaction("Attempts.tryCheck"), "Reported.catchInAnotherBean");
    assert_eq!(transaction("Reported.checkQuietly"), "Reported.catchInPrivateHelper");
    assert_eq!(transaction("CatalogImport.addOrLog"), "CatalogImport.importFirst");
}

#[test]
fn a_callback_names_the_call_that_opened_the_transaction() {
    let [scope, transaction, ..] = facts("Reported.transactionTemplate");
    assert_eq!(scope, "TransactionTemplate.executeWithoutResult()");
    assert_eq!(transaction, "Reported.transactionTemplate");
}
