//! What the lint reads from class files. A call on `<T extends B> T` with `B` a variable of the class resolves. A
//! lambda parameter typed as a member class of a generic class: the engine does not keep the outer type arguments, so
//! it answers only when the class file that declares the parameter writes none that is deprecated.
use std::path::{Path, PathBuf};
use std::process::Command;

const LIBRARY: &[(&str, &str)] = &[
    (
        "Client",
        "package lib;
         public interface Client {
             static Builder<?> bind() { return null; }
             interface Builder<B extends Builder<B>> {
                 <T extends B> T url(String url);
                 Client build();
             }
         }",
    ),
    (
        "Gone",
        "package lib; @Deprecated(forRemoval = true) public class Gone {}",
    ),
    (
        "Config",
        "package lib; import java.util.function.Consumer;
         public class Config<H> {
             public class Registry {}
             public static void kept(Consumer<Config<String>.Registry> use) {}
             public static void gone(Consumer<Config<Gone>.Registry> use) {}
             public static <T> void open(T value, Consumer<Config<T>.Registry> use) {}
             public interface Own<X> { void f(Config<Gone>.Registry registry); }
             public interface Wider<X> extends Consumer<Config<Gone>.Registry> {}
             public static void own(Own<Config<String>.Registry> use) {}
             public static void wider(Wider<Config<String>.Registry> use) {}
         }",
    ),
];

const USES: &[(&str, &str)] = &[
    ("Linked", "lib.Client built = lib.Client.bind().url(\"\").build();"),
    ("Kept", "lib.Config.kept(registry -> {});"),
    ("Deprecated_", "lib.Config.gone(registry -> {});"),
    ("Open", "lib.Config.open(\"\", registry -> {});"),
    ("Own", "lib.Config.own(registry -> {});"),
    ("Wider", "lib.Config.wider(registry -> {});"),
];

fn jdk() -> Option<PathBuf> {
    ["NITPICKER_JDK_25", "JAVA_HOME_25_X64"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .map(PathBuf::from)
}

fn compile(jdk: &Path, to: &Path, sources: &[PathBuf]) {
    let status = Command::new(jdk.join("bin/javac"))
        .args(["-nowarn", "-d"])
        .arg(to)
        .args(sources)
        .status()
        .expect("javac runs");
    assert!(status.success());
}

#[test]
fn outer_type_arguments_of_a_compiled_parameter_are_checked() {
    let Some(jdk) = jdk() else {
        assert!(std::env::var_os("CI").is_none(), "no JDK 25");
        eprintln!("javac-lint: no JDK 25 (NITPICKER_JDK_25), outer arguments are not checked");
        return;
    };
    let root = std::env::temp_dir().join(format!("nitpicker-engine-javac-lint-outer-{}", std::process::id()));
    let (library, classes, project) = (root.join("lib"), root.join("classes"), root.join("project/u"));
    std::fs::create_dir_all(&library).expect("folder");
    std::fs::create_dir_all(&project).expect("folder");
    let sources: Vec<PathBuf> = LIBRARY
        .iter()
        .map(|(name, text)| {
            let file = library.join(format!("{name}.java"));
            std::fs::write(&file, text).expect("source");
            file
        })
        .collect();
    compile(&jdk, &classes, &sources);
    for (name, call) in USES {
        let text = format!("package u;\n\nclass {name} {{\n    void run() {{\n        {call}\n    }}\n}}\n");
        std::fs::write(project.join(format!("{name}.java")), text).expect("source");
    }
    let out = root.join("report.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(root.join("project"))
        .args(["--rules", "_JavacLint", "--release", "25", "--jdk"])
        .arg(&jdk)
        .arg("--classpath")
        .arg(&classes)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    let mut handed: Vec<String> = report["handBacks"]
        .as_array()
        .expect("hand-backs")
        .iter()
        .map(|hand_back| {
            let file = Path::new(hand_back["file"].as_str().expect("file"));
            file.file_stem().expect("name").to_string_lossy().into_owned()
        })
        .collect();
    handed.sort();
    handed.dedup();
    assert_eq!(handed, ["Deprecated_", "Open", "Own", "Wider"]);
}
