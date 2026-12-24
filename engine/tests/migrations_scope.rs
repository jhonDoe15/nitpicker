mod support;

use support::{ORDERS, POM, added, changed, found, not_null};

const REQUIRED: (&str, &str) = (
    "db/migration/V2__next.sql",
    "ALTER TABLE orders ADD COLUMN r text NOT NULL;\n",
);

#[test]
fn each_module_has_its_own_dialect_and_settings() {
    let mysql = (
        "legacy/pom.xml",
        "<artifactId>mysql-connector-j</artifactId>",
    );
    let service = [
        ("service/pom.xml", POM.1),
        (
            "service/db/migration/V1__orders.sql",
            "CREATE TABLE orders (id int);\n",
        ),
        ("service/db/migration/V2__next.sql", REQUIRED.1),
        mysql,
    ];
    let base = [service[0], service[1], service[3]];
    assert_eq!(
        found("modules", &base, &service),
        vec![(
            "migration-not-null".to_string(),
            "service/db/migration/V2__next.sql".to_string(),
            1
        )]
    );
}

#[test]
fn a_commented_or_development_setting_keeps_validation_on() {
    let off = "spring.flyway.validate-on-migrate=false\n";
    for (case, name, text) in [
        (
            "comment",
            "application.properties",
            "# spring.flyway.validate-on-migrate=false\n",
        ),
        ("profile", "application-dev.properties", off),
    ] {
        let edited = (ORDERS.0, "SELECT 2;\n");
        assert_eq!(
            found(case, &[ORDERS, (name, text)], &[edited, (name, text)]),
            changed(ORDERS.0, 1),
            "{case}"
        );
    }
}

#[test]
fn a_runner_that_records_no_name_allows_a_rename_or_delete() {
    let first = ("migrations/000001_user.up.sql", "SELECT 1;\n");
    let second = ("migrations/000002_more.up.sql", "SELECT 2;\n");
    let renamed = ("migrations/000001_users.up.sql", "SELECT 1;\n");
    assert_eq!(
        found("renamed", &[first, second], &[renamed, second]),
        Vec::new()
    );
    assert_eq!(found("dropped", &[first, second], &[second]), Vec::new());
}

#[test]
fn a_column_that_may_already_exist_or_be_filled_elsewhere_is_silent() {
    for (case, sql) in [
        (
            "domain",
            "CREATE DOMAIN app.code AS text DEFAULT 'x';\nALTER TABLE orders ADD r app.code NOT NULL;",
        ),
        (
            "renamed-column",
            "ALTER TABLE orders RENAME COLUMN status TO state;\n\
             ALTER TABLE orders ADD COLUMN IF NOT EXISTS state text NOT NULL;",
        ),
        ("unterminated", "CREATE TABLE t ("),
    ] {
        assert_eq!(added(case, sql), Vec::new(), "{case}");
    }
    let empty = (
        "db/migration/V2__a.sql",
        "ALTER TABLE orders ADD COLUMN r text;\n",
    );
    let code = ("db/migration/V3__Fill.java", "class V3__Fill {}");
    let required = (
        "db/migration/V4__c.sql",
        "ALTER TABLE orders ALTER r SET NOT NULL;\n",
    );
    assert_eq!(
        found(
            "code",
            &[POM, ORDERS],
            &[POM, ORDERS, empty, code, required]
        ),
        Vec::new()
    );
}

#[test]
fn valid_postgresql_that_looks_foreign_is_still_read() {
    for (case, sql) in [
        (
            "identity",
            "ALTER TABLE orders ADD n int GENERATED ALWAYS AS IDENTITY (START WITH 100);\n\
             ALTER TABLE orders ADD r text NOT NULL;",
        ),
        (
            "backtick",
            "COMMENT ON TABLE orders IS 'see `docs`';\nALTER TABLE orders ADD r text NOT NULL;",
        ),
        (
            "bom",
            "\u{feff}\nALTER TABLE orders ADD r text NOT NULL REFERENCES x ON DELETE SET DEFAULT;",
        ),
    ] {
        assert_eq!(added(case, sql), not_null(2), "{case}");
    }
}
