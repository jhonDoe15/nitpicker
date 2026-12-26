//! `LostUpdate` (#6002) for Java: a stored number that is read, changed in the code and written back, so that one of
//! two requests at the same moment loses its change. Every line of the cases that ends in `// reported` is one
//! finding, and no other line is. What protects the number was run on Spring Boot 2.7, 3.4 and 4.1 with two requests
//! at once.
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const REPORTED: &str = "// reported";
const POSTGRES: &str = "spring.datasource.url=jdbc:postgresql://db/shop";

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
        .join("tests/fixtures/lost_update")
        .join(folder);
    let files = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect()
}

/// The compiled classes: a folder for the stubs, for each driver and for each package of the cases.
fn classes() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-lost-update");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("work folder");
        let stubs = root.join("stubs");
        for folder in ["stubs", "drivers/postgres", "drivers/mysql", "drivers/mariadb"] {
            run(Command::new("javac")
                .args(["-proc:none", "-d"])
                .arg(root.join(folder))
                .args(sources(folder)));
        }
        for folder in ["cases/shop", "cases/market", "cases/transfer"] {
            let mut javac = Command::new("javac");
            javac
                .args(["-g", "-proc:none", "-cp"])
                .arg(&stubs)
                .arg("-d")
                .arg(root.join(folder));
            run(javac.args(sources(folder)));
        }
        root
    })
}

/// The rows of the rule on one package of the cases, with these settings files and these drivers on the class path.
fn report(name: &str, package: &str, settings: &[(&str, &str)], drivers: &[&str]) -> Vec<Value> {
    let root = classes().join("runs").join(name);
    let resources = root.join("resources");
    std::fs::create_dir_all(&resources).expect("resources");
    for (file, text) in settings {
        std::fs::write(resources.join(file), text).expect("settings");
    }
    let mut text = format!("main {}\n", classes().join("cases").join(package).display());
    let _ = writeln!(
        text,
        "classpath {}\nresources {}",
        classes().join("stubs").display(),
        resources.display()
    );
    for driver in drivers {
        let _ = writeln!(text, "classpath {}", classes().join("drivers").join(driver).display());
    }
    let (input, output) = (root.join("input.txt"), root.join("effects.json"));
    std::fs::write(&input, text).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    run(engine
        .args(["effects", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let violations = report["violations"].as_array().expect("rows").iter();
    violations.filter(|row| row["rule"] == "LostUpdate").cloned().collect()
}

fn on_postgres(package: &str) -> Vec<Value> {
    report(package, package, &[("application.properties", POSTGRES)], &[])
}

fn shop() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| on_postgres("shop"))
}

/// The lines of one file that are marked and the lines that are reported have to be the same.
fn compare(rows: &[Value], package: &str, class: &str) {
    let file = format!("{class}.java");
    let source = sources(&format!("cases/{package}"))
        .into_iter()
        .find(|path| path.ends_with(&file))
        .expect("class");
    let text = std::fs::read_to_string(source).expect("case");
    let marked = text
        .lines()
        .zip(1..)
        .filter(|(line, _)| line.ends_with(REPORTED))
        .map(|(_, at)| at);
    let expected: Vec<u64> = marked.collect();
    let of_file = rows.iter().filter(|row| row["fileName"] == file.as_str());
    let mut found: Vec<u64> = of_file.map(|row| row["line"].as_u64().unwrap_or(0)).collect();
    found.sort_unstable();
    assert_eq!(found, expected, "lines of {file}");
}

macro_rules! files {
    ($rows:expr, $package:literal: $($name:ident $class:literal)*) => {
        $(#[test]
        fn $name() {
            compare(&$rows, $package, $class);
        })*
    };
}

files!(shop(), "shop":
    entities_changed_and_stored_are_reported "Reported"
    a_change_in_a_helper_is_reported_in_the_helper "Ledger"
    queries_sql_mappers_and_documents_are_reported "ReportedWrites"
    protection_that_does_not_hold_changes_nothing "WeakProtection"
    a_level_inside_an_outer_transaction_has_no_effect "Strict"
    the_annotation_of_the_method_wins_over_the_class "StrictByClass"
    locks_levels_and_database_sums_are_silent "Protected"
    versions_are_silent "Versioned"
    a_lock_in_the_code_is_silent "Locks"
    a_lock_of_the_caller_is_silent "Inner"
    other_numbers_and_rows_are_silent "Silent"
    the_transaction_of_the_caller_counts "SilentCallers"
    a_serializable_caller_is_silent "Till"
    code_that_runs_once_at_the_start_is_silent "StartCredits"
    the_column_and_the_start_of_the_sum_decide "Counters"
    callers_and_composed_annotations_are_silent "Bookings"
    each_transaction_has_its_own_level "Desk"
    lock_annotations_wrappers_and_keys_are_silent "Gates"
    statements_of_a_mapper_are_read "Mapped"
    the_version_has_to_belong_to_the_library_that_writes "OldService"
);
files!(on_postgres("market"), "market":
    a_checkout_mixes_right_and_wrong_methods "Checkout"
    a_login_counter_is_reported_once "Logins"
);

/// Runs the same five methods with other settings: which of them are reported.
fn methods(name: &str, settings: &[(&str, &str)], drivers: &[&str]) -> BTreeSet<String> {
    let rows = report(name, "transfer", settings, drivers);
    let method = |row: &Value| row["method"].as_str().unwrap_or("").replace("Transfers.", "");
    rows.iter().map(method).collect()
}

const ALWAYS: &[&str] = &["noTransaction"];
const ON_POSTGRES: &[&str] = &["defaultLevel", "noTransaction", "readCommitted"];
const ON_MYSQL: &[&str] = &["defaultLevel", "noTransaction", "readCommitted", "repeatableRead"];

macro_rules! settings {
    ($($name:ident [$($file:literal $text:expr),*] [$($driver:literal)*] $expected:expr;)*) => {
        $(#[test]
        fn $name() {
            let found = methods(stringify!($name), &[$(($file, $text)),*], &[$($driver),*]);
            let expected: BTreeSet<String> = $expected.iter().map(|method: &&str| method.to_string()).collect();
            assert_eq!(found, expected);
        })*
    };
}

settings! {
    postgres_by_its_url ["application.properties" POSTGRES] [] ON_POSTGRES;
    postgres_in_yaml ["application.yml" "spring:\n  datasource:\n    url: jdbc:postgresql://db/shop\n"] [] ON_POSTGRES;
    postgres_as_the_default_of_a_variable
        ["application.yml" "spring.datasource.url: ${DB_URL:jdbc:postgresql://localhost/shop}\n"] [] ON_POSTGRES;
    postgres_by_its_driver [] ["postgres"] ON_POSTGRES;
    postgres_in_production_and_h2_at_home [
        "application.yml" "spring.datasource.url: jdbc:h2:mem:shop\n",
        "application-prod.yml" "spring.datasource.url: jdbc:postgresql://db/shop\n"
    ] [] ON_POSTGRES;
    mysql_by_its_url ["application.properties" "spring.datasource.url=jdbc:mysql://db/shop"] [] ON_MYSQL;
    mysql_by_its_driver [] ["mysql"] ON_MYSQL;
    postgres_or_mysql_counts_only_what_both_lose [
        "application-one.properties" POSTGRES,
        "application-two.properties" "spring.datasource.url=jdbc:mysql://db/shop"
    ] [] ON_POSTGRES;
    mariadb_may_notice ["application.properties" "spring.datasource.url=jdbc:mariadb://db/shop"] [] ALWAYS;
    mariadb_with_the_url_of_mysql
        ["application.properties" "spring.datasource.url=jdbc:mysql://db/shop"] ["mariadb"] ALWAYS;
    mysql_with_the_dialect_of_mariadb [
        "application.properties" "spring.datasource.url=jdbc:mysql://db/shop\n\
            spring.jpa.database-platform=org.hibernate.dialect.MariaDBDialect"
    ] [] ALWAYS;
    postgres_or_mariadb [
        "application-one.properties" POSTGRES,
        "application-two.properties" "spring.datasource.url=jdbc:mariadb://db/shop"
    ] [] ALWAYS;
    cockroach_speaks_postgres [
        "application.properties" "spring.datasource.url=jdbc:postgresql://db:26257/shop\n\
            spring.jpa.database-platform=org.hibernate.dialect.CockroachDialect"
    ] [] ALWAYS;
    a_database_that_was_not_run
        ["application.properties" "spring.datasource.url=jdbc:sqlserver://db;databaseName=shop"] [] ALWAYS;
    only_h2 ["application.properties" "spring.datasource.url=jdbc:h2:mem:shop"] [] ALWAYS;
    a_url_that_is_not_shown ["application.properties" "spring.datasource.url=${DB_URL}"] [] ALWAYS;
    no_settings_at_all [] [] ALWAYS;
    a_url_that_is_not_shown_beside_a_driver
        ["application.properties" "spring.datasource.url=${DB_URL}"] ["postgres"] ON_POSTGRES;
    h2_at_home_beside_a_driver
        ["application.properties" "spring.datasource.url=jdbc:h2:mem:shop"] ["postgres"] ON_POSTGRES;
    a_url_wins_over_a_driver
        ["application.properties" "spring.datasource.url=jdbc:sqlserver://db"] ["postgres"] ALWAYS;
    a_level_in_the_url [
        "application.properties"
        "spring.datasource.url=jdbc:mysql://db/shop?sessionVariables=transaction_isolation='SERIALIZABLE'"
    ] [] ["noTransaction", "readCommitted", "repeatableRead"];
    a_level_in_the_first_statement_of_a_connection [
        "application.properties" "spring.datasource.url=jdbc:postgresql://db/shop\n\
            spring.datasource.hikari.connection-init-sql=set default_transaction_isolation = 'serializable'"
    ] [] ["noTransaction", "readCommitted"];
    a_level_of_the_tomcat_pool [
        "application.properties" "spring.datasource.url=jdbc:postgresql://db/shop\n\
            spring.datasource.tomcat.default-transaction-isolation=8"
    ] [] ["noTransaction", "readCommitted"];
    a_serializable_pool_protects_only_transactions [
        "application.properties" "spring.datasource.url=jdbc:postgresql://db/shop\n\
            spring.datasource.hikari.transaction-isolation=TRANSACTION_SERIALIZABLE"
    ] [] ["noTransaction", "readCommitted"];
    a_repeatable_pool_on_postgres [
        "application.yml" "spring:\n  datasource:\n    url: jdbc:postgresql://db/shop\n    hikari:\n      \
            transaction-isolation: TRANSACTION_REPEATABLE_READ\n"
    ] [] ["noTransaction", "readCommitted"];
    a_repeatable_pool_on_mysql [
        "application.properties" "spring.datasource.url=jdbc:mysql://db/shop\n\
            spring.datasource.hikari.transaction-isolation=TRANSACTION_REPEATABLE_READ"
    ] [] ON_MYSQL;
    a_level_of_the_pool_that_is_not_shown [
        "application.properties" "spring.datasource.url=jdbc:postgresql://db/shop\n\
            spring.datasource.hikari.transaction-isolation=${DB_LEVEL}"
    ] [] ["noTransaction", "readCommitted"];
    the_level_of_hibernate_has_no_effect_with_a_pool [
        "application.properties" "spring.datasource.url=jdbc:postgresql://db/shop\n\
            spring.jpa.properties.hibernate.connection.isolation=8"
    ] [] ON_POSTGRES;
}

/// What the message is made of, besides the method: the number, why what the code does is no help, and the library
/// whose words the fix is in.
fn facts(method: &str) -> Value {
    facts_of(shop(), method)
}

fn facts_of(rows: &[Value], method: &str) -> Value {
    let found: Vec<&Value> = rows.iter().filter(|row| row["method"] == method).collect();
    let [row] = found[..] else {
        panic!("{method}: {found:?}")
    };
    let named = ["value", "library", "reason", "level", "database", "outer"].map(|key| (key.to_string(), &row[key]));
    json!(
        named
            .into_iter()
            .filter(|(_, fact)| !fact.is_null())
            .collect::<std::collections::BTreeMap<_, _>>()
    )
}

#[test]
fn a_row_names_the_number_and_the_library() {
    let plain = |value: &str, library: &str| json!({ "value": value, "library": library, "reason": "none" });
    assert_eq!(
        facts("Reported.savedWithoutTransaction"),
        plain("Account.credits", "jpa")
    );
    assert_eq!(facts("Reported.methodOfTheEntity"), plain("Account.credits", "jpa"));
    assert_eq!(facts("ReportedWrites.plainSql"), plain("account.credits", "jdbc"));
    assert_eq!(facts("ReportedWrites.rowOfAMapper"), plain("Quota.credits", "mybatis"));
    assert_eq!(facts("ReportedWrites.document"), plain("Page.credits", "mongodb"));
}

#[test]
fn a_row_names_all_numbers_of_one_call_in_the_order_they_are_written() {
    assert_eq!(facts("Counters.twoAtOnce")["value"], "Member.points, Member.quantity");
}

#[test]
fn the_level_of_the_pool_is_not_called_the_default() {
    let settings = "spring.datasource.url=jdbc:mysql://db/shop\n\
        spring.datasource.hikari.transaction-isolation=TRANSACTION_REPEATABLE_READ";
    let rows = report("pool-level", "transfer", &[("application.properties", settings)], &[]);
    let level = json!({
        "value": "account.credits", "library": "jdbc", "reason": "level", "level": "REPEATABLE_READ",
        "database": "MySQL"
    });
    assert_eq!(facts_of(&rows, "Transfers.defaultLevel"), level);
}

#[test]
fn a_row_says_why_the_transaction_lock_or_version_does_not_help() {
    let why = |method: &str, value: &str, library: &str, reason: Value| {
        let mut expected = json!({ "value": value, "library": library });
        expected
            .as_object_mut()
            .expect("facts")
            .extend(reason.as_object().expect("reason").clone());
        assert_eq!(facts(method), expected, "{method}");
    };
    let of_account = |name: &str, reason: Value| {
        why(&format!("WeakProtection.{name}"), "Account.credits", "jpa", reason);
    };
    let default = json!({ "reason": "defaultLevel", "database": "PostgreSQL" });
    why("Reported.savedInTransaction", "Account.credits", "jpa", default.clone());
    of_account("defaultTemplate", default);
    let level = json!({ "reason": "level", "level": "READ_COMMITTED", "database": "PostgreSQL" });
    of_account("readCommitted", level);
    of_account("lockAfterTheRead", json!({ "reason": "lateLock" }));
    of_account("lockedCopyAfterTheRead", json!({ "reason": "lateLock" }));
    of_account(
        "nativeLockWithoutTransaction",
        json!({ "reason": "lockWithoutTransaction" }),
    );
    let unlocked = json!({ "reason": "lockWithoutTransaction" });
    why(
        "WeakProtection.sqlLockWithoutTransaction",
        "account.credits",
        "jdbc",
        unlocked,
    );
    let proxy = json!({ "reason": "ownCall", "level": "SERIALIZABLE" });
    of_account("serializableButCalledFromInside", proxy);
    let outer = "WeakProtection.serializableJoinsTheOuterTransaction";
    let joined = json!({ "reason": "joined", "level": "SERIALIZABLE", "outer": outer });
    why("Strict.joined", "Account.credits", "jpa", joined);
    let skipped = json!({ "reason": "queryIgnoresVersion" });
    why(
        "WeakProtection.updateQuerySkipsTheVersion",
        "Ticket.credits",
        "jpa",
        skipped,
    );
    let excluded = json!({ "reason": "columnIgnoresVersion" });
    why(
        "WeakProtection.versionLeavesTheColumnOut",
        "Meter.credits",
        "jpa",
        excluded,
    );
    let compared = json!({ "reason": "readAgainOnSave" });
    why(
        "WeakProtection.comparedColumnsWithoutTransaction",
        "Seat.credits",
        "jpa",
        compared,
    );
    let limit = json!({ "reason": "limitOnly" });
    why(
        "ReportedWrites.updateQueryThatOnlyChecksTheLimit",
        "Account.credits",
        "jpa",
        limit,
    );
}
