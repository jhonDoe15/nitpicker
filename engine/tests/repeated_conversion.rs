use std::path::PathBuf;
use std::process::Command;

fn run(name: &str, files: &[(&str, &str)]) -> Vec<(String, String)> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-conversions-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let (list, out) = (root.join("list.txt"), root.join("out.json"));
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(&list, names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java-repeats", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let found = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().expect("text").to_string();
            (text("file"), text("message"))
        })
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    found
}

const USER: (&str, &str) = (
    "p/User.java",
    "package p;\npublic class User {\n  public String getId() { return null; }\n  public String getName() { return null; }\n  public String getMail() { return null; }\n}\n",
);
const DTO: (&str, &str) = (
    "p/Dto.java",
    "package p;\npublic class Dto {\n  public Dto() {}\n  public Dto(String a, String b, String c) {}\n  public void setId(String v) {}\n  public void setName(String v) {}\n  public void setMail(String v) {}\n  public void setNote(String v) {}\n}\n",
);

fn class(name: &str, body: &str) -> (String, String) {
    (
        format!("p/{name}.java"),
        format!("package p;\nclass {name} {{\n  {body}\n}}\n"),
    )
}

const BUILD: &str = "return new Dto(user.getId(), user.getName(), user.getMail());";
const SET: &str = "Dto dto = new Dto();\n    dto.setId(user.getId());\n    dto.setName(user.getName());\n    dto.setMail(user.getMail());\n    return dto;";

fn mapper(body: &str) -> (String, String) {
    class("Mapper", &format!("static Dto toDto(User user) {{\n    {body}\n  }}"))
}

fn files(name: &str, converter: &str, site: &str) -> Vec<String> {
    let (a, b) = (mapper(converter), class("Site", site));
    run(name, &[USER, DTO, (&a.0, &a.1), (&b.0, &b.1)])
        .into_iter()
        .map(|(file, _)| file)
        .collect()
}

#[test]
fn a_second_way_to_build_the_same_type_is_reported() {
    let constructor = "void send(User u) { consume(new Dto(u.getId(), u.getName(), u.getMail())); }";
    assert_eq!(files("constructor", BUILD, constructor), ["p/Site.java"]);
    let setters = "Object send(User u) {\n    var out = new Dto();\n    out.setName(u.getName());\n    out.setId(u.getId());\n    out.setMail(u.getMail());\n    return out.toString();\n  }";
    assert_eq!(files("setters", SET, setters), ["p/Site.java"]);
}

#[test]
fn another_mapping_or_a_part_of_it_stays_silent() {
    for (index, site) in [
        "void send(User u) { consume(new Dto(u.getName(), u.getId(), u.getMail())); }",
        "void send(User u, User v) { consume(new Dto(u.getId(), u.getName(), v.getMail())); }",
        "void send(User u) { consume(new Dto(u.getId(), u.getName(), null)); }",
        "void send(User u) { var d = new Dto(); d.setId(u.getId()); d.setName(u.getName()); }",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            files(&format!("differs-{index}"), BUILD, site),
            Vec::<String>::new(),
            "{site}"
        );
    }
    let lost = "void send(User u) { var d = new Dto(); d.setId(u.getId()); d.setName(u.getName()); }";
    assert_eq!(files("part", SET, lost), Vec::<String>::new());
}

#[test]
fn a_method_that_does_more_than_build_is_not_a_converter() {
    let logged = format!("audit(user);\n    {BUILD}");
    let site = "void send(User u) { consume(new Dto(u.getId(), u.getName(), u.getMail())); }";
    assert_eq!(files("impure", &logged, site), Vec::<String>::new());
}

#[test]
fn two_converters_are_told_to_become_one() {
    let (a, b) = (
        mapper(BUILD),
        class("Other", &format!("private Dto map(User user) {{\n    {BUILD}\n  }}")),
    );
    let found = run("two", &[USER, DTO, (&a.0, &a.1), (&b.0, &b.1)]);
    assert_eq!(found.len(), 2);
    assert!(
        found.iter().all(|(_, message)| message.contains("second converter")),
        "{found:?}"
    );
}

const RICH: (&str, &str) = (
    "p/Dto.java",
    "package p;\npublic class Dto {\n  public Dto() {}\n  public Dto(String a, String b, String c) {}\n  public void setId(String v) {}\n  public void setName(String v) {}\n  public void setMail(String v) {}\n  public void setNote(String v) {}\n  public static Making builder() { return null; }\n  public static Making builder(String seed) { return null; }\n  public static class Making {\n    public Making id(String v) { return this; }\n    public Making name(String v) { return this; }\n    public Making mail(String v) { return this; }\n    public Dto build() { return null; }\n  }\n}\n",
);

const CHAIN: &str = "return Dto.builder().id(user.getId()).name(user.getName()).mail(user.getMail()).build();";
const PLAIN_SITE: &str = "void send(User u) { consume(new Dto(u.getId(), u.getName(), u.getMail())); }";

fn findings(name: &str, converter: &str, site: &str) -> Vec<(String, String)> {
    let (a, b) = (class("Mapper", converter), class("Site", site));
    run(name, &[USER, RICH, (&a.0, &a.1), (&b.0, &b.1)])
}

#[test]
fn a_builder_chain_is_compared_with_its_entry_and_every_write() {
    let converter = format!("static Dto toDto(User user) {{ {CHAIN} }}");
    let site = |chain: &str| format!("void send(User user) {{ consume({chain}); }}");
    let same = "Dto.builder().id(user.getId()).name(user.getName()).mail(user.getMail()).build()";
    assert_eq!(findings("chain", &converter, &site(same)).len(), 1);
    let seeded = "Dto.builder(user.getId()).id(user.getId()).name(user.getName()).mail(user.getMail()).build()";
    assert_eq!(findings("seeded", &converter, &site(seeded)), []);
    let twice = "Dto.builder().id(user.getName()).id(user.getId()).name(user.getName()).mail(user.getMail()).build()";
    assert_eq!(findings("twice", &converter, &site(twice)), []);
}

#[test]
fn a_converter_the_advice_cannot_stand_for_is_ignored() {
    let body = "new Dto(user.getId(), user.getName(), user.getMail())";
    for (index, converter) in [
        format!("static Dto toDto(User user) {{ Dto d = {body}; d.setNote(\"x\"); return d; }}"),
        format!("static Object toDto(User user) {{ return {body}; }}"),
        format!("@Deprecated static Dto toDto(User user) {{ return {body}; }}"),
        format!("static <T> Dto toDto(User user) {{ return {body}; }}"),
        "static Dto toDto(User user) { return new Dto(user.nextId(), user.getName(), user.getMail()); }".to_string(),
        format!("static Object hold = new Object() {{ Dto toDto(User user) {{ return {body}; }} }};"),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            findings(&format!("ignored-{index}"), converter, PLAIN_SITE),
            [],
            "{converter}"
        );
    }
    let converter = format!("static Dto toDto(User user) {{ return {body}; }}");
    let anonymous = "void send(User u) { consume(new Dto(u.getId(), u.getName(), u.getMail()) {}); }";
    assert_eq!(findings("anonymous", &converter, anonymous), []);
}

#[test]
fn the_call_is_advised_only_for_a_static_method_the_site_can_reach() {
    let body = "return new Dto(user.getId(), user.getName(), user.getMail());";
    for (index, modifiers, called) in [(0, "static", true), (1, "", false), (2, "private static", false)] {
        let found = findings(
            &format!("reach-{index}"),
            &format!("{modifiers} Dto toDto(User user) {{ {body} }}"),
            PLAIN_SITE,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.contains("call it with `u`"), called, "{}", found[0].1);
    }
}

#[test]
fn another_module_is_not_told_to_call_a_method_it_may_not_see() {
    let converter = (
        "a/src/main/java/p/Mapper.java",
        "package p;\npublic class Mapper {\n  public static Dto toDto(User user) { return new Dto(user.getId(), user.getName(), user.getMail()); }\n}\n",
    );
    let (path, text) = class("Site", PLAIN_SITE);
    for (index, root) in ["b/src/main/java/", "a/src/jmh/java/"].iter().enumerate() {
        let moved = format!("{root}{path}");
        assert_eq!(
            run(&format!("module-{index}"), &[USER, DTO, converter, (&moved, &text)]),
            []
        );
    }
}
