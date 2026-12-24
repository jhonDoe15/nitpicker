mod support;

use support::found;

const ENTITY: &str = "package a;\nimport jakarta.persistence.*;\n@Entity\nclass Order {\n  @Id Long id;\n  \
    @Enumerated\n  private Status status;\n}\n";
const NAMED: &str = "package a;\nimport jakarta.persistence.*;\n@Entity\nclass Order {\n  @Id Long id;\n  \
    @Enumerated(EnumType.STRING)\n  private Status status;\n}\n";

fn status(constants: &str) -> String {
    format!("package a;\npublic enum Status {{ {constants} }}\n")
}

fn run(case: &str, entity: &str, base: &str, head: &str, extra: &[(&str, &str)]) -> usize {
    let (base, head) = (status(base), status(head));
    let mut after = vec![
        ("src/a/Order.java", entity),
        ("src/a/Status.java", head.as_str()),
    ];
    after.extend_from_slice(extra);
    let before = [
        ("src/a/Order.java", entity),
        ("src/a/Status.java", base.as_str()),
    ];
    found(case, &before, &after).len()
}

#[test]
fn a_stored_position_or_name_that_changes_is_reported() {
    assert_eq!(
        run("insert", ENTITY, "NEW, PAID", "NEW, HELD, PAID", &[]),
        1
    );
    assert_eq!(run("reorder", ENTITY, "NEW, PAID", "PAID, NEW", &[]), 1);
    assert_eq!(run("drop-last", ENTITY, "NEW, PAID", "NEW", &[]), 1);
    assert_eq!(run("rename", NAMED, "NEW, PAID", "NEW, SETTLED", &[]), 1);
}

#[test]
fn a_change_stored_rows_survive_is_silent() {
    assert_eq!(
        run("append", ENTITY, "NEW, PAID", "NEW, PAID, HELD", &[]),
        0
    );
    assert_eq!(
        run("name-reorder", NAMED, "NEW, PAID", "HELD, PAID, NEW", &[]),
        0
    );
    let rewrite = ("db/migration/V9__s.sql", "UPDATE orders SET status = 1;\n");
    assert_eq!(
        run("migrated", ENTITY, "NEW, PAID", "PAID, NEW", &[rewrite]),
        0
    );
    let converted = "package a;\nimport jakarta.persistence.*;\n@Entity\nclass Order {\n  \
        @Convert(converter = C.class)\n  private Status status;\n}\n";
    assert_eq!(
        run("converted", converted, "NEW, PAID", "PAID, NEW", &[]),
        0
    );
    let plain = "package a;\nclass Order {\n  private Status status;\n}\n";
    assert_eq!(run("not-stored", plain, "NEW, PAID", "PAID, NEW", &[]), 0);
    let automatic = (
        "src/a/C.java",
        "package a;\nimport jakarta.persistence.*;\n@Converter(autoApply = true)\n\
         class C implements AttributeConverter<Status, String> {}\n",
    );
    assert_eq!(
        run("auto", ENTITY, "NEW, PAID", "PAID, NEW", &[automatic]),
        0
    );
}
