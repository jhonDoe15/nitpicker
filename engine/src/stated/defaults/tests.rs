use super::*;
use crate::stated::facts::Family;

fn stated(file: &str, package: &str, source: &str) -> Stated {
    let mut stated = Stated::new(file, Family::Java, package.to_string());
    let folder = std::env::temp_dir().join(format!("nitpicker-defaults-{}", std::process::id()));
    let path = folder.join(file);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    std::fs::write(&path, source).expect("source");
    let parsed = crate::engine::runner::parse(&path, &crate::java::Java).expect("java");
    java::read(&parsed, &mut stated);
    stated
}

fn reported(files: &[Stated]) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = findings(files).into_iter().map(|it| (it.file, it.line)).collect();
    found.sort();
    found
}

fn value(annotation: &str) -> String {
    format!("class A {{\n    @Value(\"{annotation}\")\n    String a;\n}}\n")
}

#[test]
fn reports_the_read_that_differs_from_the_usual_default() {
    let files = [
        stated("usual/One.java", "", &value("${upload.limit:10}")),
        stated("usual/Two.java", "", &value("${upload.limit:100}")),
        stated("usual/Three.java", "", &value("${upload.limit:10}")),
    ];
    assert_eq!(reported(&files), vec![("usual/Two.java".to_string(), 2)]);
}

#[test]
fn reads_system_and_environment_calls() {
    let calls = [
        "System.getProperty(\"wait\", \"5s\");",
        "System.getProperty(\"wait\", \"500\");",
        "env.getProperty(\"size\", Integer.class, 1);",
        "this.env.getProperty(\"size\", \"2\");",
        "System.getenv().getOrDefault(\"HOST\", \"a\");",
        "System.getenv().getOrDefault(\"HOST\", \"b\");",
    ];
    let spring = "import org.springframework.core.env.Environment;";
    let source = format!(
        "{spring}\nclass A {{ Environment env;\n void a() {{\n{}\n }}\n}}\n",
        calls.join("\n")
    );
    let found = reported(&[stated("calls/A.java", "", &source)]);
    let lines: Vec<usize> = found.into_iter().map(|(_, line)| line).collect();
    assert_eq!(lines, vec![5, 7, 9]);
}

#[test]
fn accepts_one_default_written_in_two_ways() {
    let pairs = [
        ("10", " 10"),
        ("10000", "10_000"),
        ("on", "true"),
        ("READ_COMMITTED", "read-committed"),
        ("10MB", "10485760B"),
        ("5s", "5000"),
        ("TRUE", "true"),
        ("a,b", "a, b"),
        ("PT30S", "30s"),
    ];
    for (index, (one, other)) in pairs.iter().enumerate() {
        let files = [
            stated(&format!("same/One{index}.java"), "", &value(&format!("${{key:{one}}}"))),
            stated(
                &format!("same/Two{index}.java"),
                "",
                &value(&format!("${{key:{other}}}")),
            ),
        ];
        assert_eq!(reported(&files), Vec::new(), "{one} and {other}");
    }
}

#[test]
fn leaves_reads_that_cannot_conflict() {
    let first = value("${key:10}");
    let quiet = [
        ("empty", "", value("${key:}")),
        ("none", "", value("${key}")),
        ("nested", "", value("${key:${other}}")),
        ("module", "other", value("${key:20}")),
        (
            "profile",
            "",
            "@Profile(\"dev\")\nclass A {\n    @Value(\"${key:20}\")\n    String a;\n}\n".to_string(),
        ),
        (
            "map",
            "",
            "class A {\n    void a() {\n        properties.getProperty(\"key\", \"20\");\n    }\n}\n".to_string(),
        ),
        (
            "variable",
            "",
            "class A {\n    void a() {\n        System.getenv().getOrDefault(\"key\", \"20\");\n    }\n}\n".to_string(),
        ),
    ];
    for (name, package, source) in quiet {
        let files = [
            stated("quiet/One.java", "", &first),
            stated(&format!("quiet/{name}.java"), package, &source),
        ];
        assert_eq!(reported(&files), Vec::new(), "{name}");
    }
}

#[test]
fn leaves_code_that_only_looks_like_a_conflict() {
    let call = |imports: &str, declared: &str| {
        format!("{imports}\nclass A {{ void a({declared} env) {{ env.getProperty(\"key\", \"20\"); }} }}\n")
    };
    let conditional = |value: &str| format!("@ConditionalOnProperty(name = \"store\")\n{}", self::value(value));
    let quiet = [
        ("src/integrationTest/java/A.java", value("${key:20}")),
        ("src/main/java/AITCase.java", value("${key:20}")),
        ("src/main/java/Spel.java", value("${key:#{null}}")),
        ("b/src/main/java/B.java", value("${key:20}")),
        (
            "src/main/java/Own.java",
            call("import com.acme.Environment;", "Environment"),
        ),
        ("src/main/java/Raw.java", call("", "Properties")),
    ];
    for (file, source) in quiet {
        let files = [
            stated("src/main/java/One.java", "", &value("${key:10}")),
            stated(file, "", &source),
        ];
        assert_eq!(reported(&files), Vec::new(), "{file}");
    }
    let alternatives = [
        stated("when/One.java", "", &conditional("${key:10}")),
        stated("when/Two.java", "", &conditional("${key:20}")),
    ];
    assert_eq!(reported(&alternatives), Vec::new());
}
