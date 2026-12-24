mod support;

use support::{found, found_with};

const ENTITY: &str = "package a;\nimport jakarta.persistence.*;\nimport org.hibernate.annotations.*;\n\
    @Entity\nclass Order {\n  @Id Long id;\n  @JdbcTypeCode(SqlTypes.JSON)\n  private Settings settings;\n}\n";

fn settings(components: &str) -> String {
    format!("package a;\nrecord Settings({components}) {{}}\n")
}

fn run(case: &str, entity: &str, base: &str, head: &str, extra: &[(&str, &str)]) -> usize {
    let mut before = vec![("src/a/Order.java", entity), ("src/a/Settings.java", base)];
    let mut after = vec![("src/a/Order.java", entity), ("src/a/Settings.java", head)];
    after.extend_from_slice(extra);
    before.extend(extra.iter().filter(|(path, _)| path.ends_with(".java")));
    before.retain(|(_, text)| !text.is_empty());
    found_with(case, &["--stored-json"], &before, &after).len()
}

fn plain(case: &str, base: &str, head: &str) -> usize {
    run(case, ENTITY, &settings(base), &settings(head), &[])
}

#[test]
fn a_change_old_rows_cannot_satisfy_is_reported() {
    let base = "String locale, int size";
    assert_eq!(plain("renamed", base, "String language, int size"), 1);
    assert_eq!(plain("removed", base, "int size"), 1);
    assert_eq!(
        plain("listed", base, "java.util.List<String> locale, int size"),
        1
    );
    let nested = "package a;\nrecord Settings(Theme theme) {\n  record Theme(String COLOR) {}\n}\n";
    let head = nested.replace("COLOR", "tint");
    assert_eq!(run("nested", ENTITY, nested, &head, &[]), 1);
}

#[test]
fn a_change_old_rows_survive_is_silent() {
    let base = "String locale, int size";
    assert_eq!(
        plain("added", base, "String locale, int size, String zone"),
        0
    );
    assert_eq!(plain("widened", base, "String locale, long size"), 0);
    assert_eq!(
        plain(
            "aliased",
            base,
            "@JsonAlias(\"locale\") String language, int size"
        ),
        0
    );
    assert_eq!(
        plain(
            "pinned",
            base,
            "@JsonProperty(\"locale\") String language, int size"
        ),
        0
    );
    let ignoring =
        "package a;\n@JsonIgnoreProperties(ignoreUnknown = true)\nrecord Settings(int size) {}\n";
    assert_eq!(run("ignoring", ENTITY, &settings(base), ignoring, &[]), 0);
    let custom = "package a;\n@JsonDeserialize(using = D.class)\nrecord Settings(String language, int size) {}\n";
    assert_eq!(run("custom", ENTITY, &settings(base), custom, &[]), 0);
    let rewrite = (
        "db/migration/V9__s.sql",
        "UPDATE orders SET settings = '{}';\n",
    );
    let head = settings("String language, int size");
    assert_eq!(
        run("migrated", ENTITY, &settings(base), &head, &[rewrite]),
        0
    );
    let unstored = "package a;\nclass Order {\n  private Settings settings;\n}\n";
    assert_eq!(run("unstored", unstored, &settings(base), &head, &[]), 0);
    assert_eq!(run("new-type", ENTITY, "", &head, &[]), 0);
}

#[test]
fn a_converter_reports_a_rename_and_keeps_quiet_on_a_removal() {
    let entity = "package a;\nimport jakarta.persistence.*;\n@Entity\nclass Order {\n  \
        @Convert(converter = SettingsConverter.class)\n  private Settings settings;\n}\n";
    let converter = (
        "src/a/SettingsConverter.java",
        "package a;\nclass SettingsConverter implements AttributeConverter<Settings, String> {\n  \
         String a(Settings s) { return mapper.writeValueAsString(s); }\n  \
         Settings b(String s) { return mapper.readValue(s, Settings.class); }\n}\n",
    );
    let base = settings("String locale, int size");
    let renamed = settings("String language, int size");
    assert_eq!(
        run("conv-renamed", entity, &base, &renamed, &[converter]),
        1
    );
    let removed = settings("int size");
    assert_eq!(
        run("conv-removed", entity, &base, &removed, &[converter]),
        0
    );
}

#[test]
fn accessors_mappers_and_annotations_keep_a_name_readable() {
    let base = "package a;\nclass Settings {\n  private String locale;\n  \
        public String getLocale() { return locale; }\n}\n";
    let kept = "package a;\nclass Settings {\n  private String language;\n  \
        public String getLocale() { return language; }\n  public String getLanguage() { return language; }\n}\n";
    assert_eq!(run("accessor", ENTITY, base, kept, &[]), 0);
    for (case, after) in [
        ("constant", "@JsonProperty(Keys.LOCALE) String language"),
        ("ignored", "@JsonIgnore String locale"),
    ] {
        assert_eq!(plain(case, "String locale", after), 0, "{case}");
    }
    let shaped = "package a;\n@JsonNaming(S.class)\nrecord Settings(String user_name) {}\n";
    assert_eq!(
        run("naming", ENTITY, &settings("String userName"), shaped, &[]),
        0
    );
    assert_eq!(plain("characters", "String pin", "char[] pin"), 0);
}

#[test]
fn nothing_is_reported_without_the_flag() {
    let (old, new) = (settings("String a"), settings("String b"));
    let before = [
        ("src/a/Order.java", ENTITY),
        ("src/a/Settings.java", old.as_str()),
    ];
    let after = [
        ("src/a/Order.java", ENTITY),
        ("src/a/Settings.java", new.as_str()),
    ];
    assert!(found("unflagged", &before, &after).is_empty());
}
