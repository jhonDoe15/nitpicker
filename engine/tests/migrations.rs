mod support;

use support::{ORDERS, POM, added, changed, found, not_null};

#[test]
fn a_required_column_without_a_default_fails_on_rows() {
    assert_eq!(
        added(
            "plain",
            "ALTER TABLE orders ADD COLUMN region text NOT NULL;\n"
        ),
        not_null(1)
    );
    let several = "-- note\nALTER TABLE ONLY public.orders\n  ADD COLUMN a numeric(10, 2) DEFAULT 0,\n\
        \x20\x20ADD region text NOT NULL;\n";
    assert_eq!(added("several", several), not_null(4));
    let generated = "-- Added the column to the `orders` table\n\
        ALTER TABLE \"orders\" DROP COLUMN \"status\",\nADD COLUMN \"at\" TIMESTAMP(3) NOT NULL;\n";
    assert_eq!(added("commented", generated), not_null(3));
}

#[test]
fn a_column_added_empty_then_required_fails_on_rows() {
    let sql = "ALTER TABLE orders ADD COLUMN region text;\n\
        ALTER TABLE orders ALTER COLUMN region SET NOT NULL;\n";
    assert_eq!(added("set", sql), not_null(2));
}

#[test]
fn a_column_with_a_value_for_every_row_is_silent() {
    for (case, sql) in [
        (
            "default",
            "ALTER TABLE orders ADD COLUMN region text NOT NULL DEFAULT 'none';",
        ),
        (
            "serial",
            "ALTER TABLE orders ADD COLUMN number bigserial NOT NULL;",
        ),
        (
            "generated",
            "ALTER TABLE orders ADD COLUMN n int GENERATED ALWAYS AS IDENTITY NOT NULL;",
        ),
        ("nullable", "ALTER TABLE orders ADD COLUMN region text;"),
        (
            "existing",
            "ALTER TABLE orders ALTER COLUMN status SET NOT NULL;",
        ),
        (
            "filled",
            "ALTER TABLE orders ADD COLUMN r text;\nUPDATE orders SET r = 'a';\n\
                ALTER TABLE orders ALTER r SET NOT NULL;",
        ),
        (
            "block",
            "ALTER TABLE orders ADD COLUMN r text;\nDO $$ BEGIN PERFORM 1; END $$;\n\
                ALTER TABLE orders ALTER r SET NOT NULL;",
        ),
        (
            "emptied",
            "TRUNCATE TABLE orders;\nALTER TABLE orders ADD COLUMN r text NOT NULL;",
        ),
        (
            "new-table",
            "CREATE TABLE items (id int);\nALTER TABLE items ADD COLUMN r text NOT NULL;",
        ),
        (
            "unknown-table",
            "ALTER TABLE elsewhere ADD COLUMN r text NOT NULL;",
        ),
        (
            "text",
            "SELECT 'ALTER TABLE orders ADD COLUMN r text NOT NULL';\n\
                /* ALTER TABLE orders ADD r int NOT NULL; */",
        ),
    ] {
        assert_eq!(added(case, sql), Vec::new(), "{case}");
    }
}

#[test]
fn other_databases_and_old_migrations_are_silent() {
    let required = (
        "db/migration/V2__next.sql",
        "ALTER TABLE orders ADD COLUMN r text NOT NULL;\n",
    );
    let mysql = ("pom.xml", "<artifactId>mysql-connector-j</artifactId>");
    assert_eq!(
        found("mysql", &[mysql, ORDERS], &[mysql, ORDERS, required]),
        Vec::new()
    );
    assert_eq!(found("unknown", &[ORDERS], &[ORDERS, required]), Vec::new());
    assert_eq!(
        found("old", &[POM, ORDERS, required], &[POM, ORDERS, required]),
        Vec::new()
    );
}

#[test]
fn an_edited_renamed_or_deleted_migration_is_reported() {
    let edited = (
        ORDERS.0,
        "CREATE TABLE orders (\n  id bigint PRIMARY KEY,\n  status varchar(8)\n);\n",
    );
    assert_eq!(found("edit", &[ORDERS], &[edited]), changed(ORDERS.0, 3));
    let renamed = ("db/migration/V3__orders.sql", ORDERS.1);
    assert_eq!(found("rename", &[ORDERS], &[renamed]), changed(ORDERS.0, 1));
    let other = ("db/migration/V2__other.sql", "SELECT 1;\n");
    assert_eq!(
        found("delete", &[ORDERS, other], &[other]),
        changed(ORDERS.0, 1)
    );
}

#[test]
fn a_change_the_runner_does_not_see_is_silent() {
    let endings = (
        ORDERS.0,
        "CREATE TABLE orders (\r\n  id bigint PRIMARY KEY,\r\n  status text\r\n);\r\n",
    );
    assert_eq!(found("endings", &[ORDERS], &[endings]), Vec::new());
    let moved = ("app/db/migration/V1__orders.sql", ORDERS.1);
    assert_eq!(found("moved", &[ORDERS], &[moved]), Vec::new());
    assert_eq!(found("removed-module", &[ORDERS], &[]), Vec::new());
    let repeatable = [
        ("db/migration/R__view.sql", "SELECT 1;"),
        ("db/migration/R__view.sql", "SELECT 2;"),
    ];
    assert_eq!(
        found("repeatable", &repeatable[..1], &repeatable[1..]),
        Vec::new()
    );
    let tests = [
        ("src/test/resources/db/migration/V1__a.sql", "SELECT 1;"),
        ("src/test/resources/db/migration/V1__a.sql", "SELECT 2;"),
    ];
    assert_eq!(found("tests", &tests[..1], &tests[1..]), Vec::new());
    let commented = [
        (ORDERS.0, "SELECT 1;\nSELECT 2;\n"),
        (ORDERS.0, "SELECT 1;\n\nSELECT 2;\n"),
    ];
    assert_eq!(found("blank", &commented[..1], &commented[1..]), Vec::new());
    let java = [
        ("db/migration/V2__Fill.java", "class V2__Fill {}"),
        ("db/migration/V2__Fill.java", "// docs\nclass V2__Fill {}"),
    ];
    assert_eq!(found("java", &java[..1], &java[1..]), Vec::new());
    let knex = [
        (
            "migrations/20240101000000_a.ts",
            "export const up = (k) => k.schema.dropTable('a');\n",
        ),
        (
            "migrations/20240101000000_a.ts",
            "// why\nexport const up = (k) =>\n  k.schema.dropTable('a');\n",
        ),
    ];
    assert_eq!(found("layout", &knex[..1], &knex[1..]), Vec::new());
    let off = (
        "application.properties",
        "spring.flyway.validate-on-migrate=false\n",
    );
    let edited = (ORDERS.0, "SELECT 2;\n");
    assert_eq!(found("off", &[ORDERS, off], &[edited, off]), Vec::new());
}
