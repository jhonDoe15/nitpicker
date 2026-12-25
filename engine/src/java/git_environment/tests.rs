use super::GitWithInheritedEnvironmentInTest;
use crate::engine::FileRule;
use crate::engine::source::SourceFile;

fn lines(path: &str, text: &str) -> Vec<usize> {
    let tree = crate::engine::runner::parse_text(text, &crate::java::Java).expect("tree");
    let file = SourceFile {
        path: path.into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let mut out = Vec::new();
    GitWithInheritedEnvironmentInTest.check(&file, &mut out);
    out.iter().map(|found| found.line).collect()
}

const TEST: &str = "src/test/java/shop/RepoTest.java";
const HELPERS: &str = r#"
class Repo {
    void chained(Path dir) throws Exception {
        new ProcessBuilder("git", "init", "-b", "main").directory(dir.toFile()).start();
    }
    void bound(File dir) throws Exception {
        ProcessBuilder builder = new ProcessBuilder(List.of("git", "commit", "-m", "first"));
        builder.directory(dir);
        builder.start();
    }
    void built(Path dir, String... arguments) throws Exception {
        List<String> command = new ArrayList<>();
        command.add("git");
        command.addAll(List.of(arguments));
        new ProcessBuilder(command).directory(dir.toFile()).start();
    }
    void run(File dir) throws Exception {
        Runtime.getRuntime().exec("git add .", null, dir);
    }
    @TempDir Path folder;
}
"#;

#[test]
fn writes_in_another_folder_with_the_parent_environment_are_reported() {
    assert_eq!(lines(TEST, HELPERS), vec![4, 7, 15, 18]);
    assert_eq!(lines("src/integrationTest/java/shop/Repo.java", HELPERS).len(), 4);
}

#[test]
fn main_code_reads_and_the_project_folder_are_quiet() {
    assert_eq!(lines("src/main/java/shop/Repo.java", HELPERS), Vec::<usize>::new());
    let reads = r#"
class Repo {
    void all(File dir) throws Exception {
        new ProcessBuilder("git", "rev-parse", "HEAD").directory(dir).start();
        new ProcessBuilder("git", "status").directory(dir).start();
        new ProcessBuilder("git", "add", ".").start();
        new ProcessBuilder("git", "add", ".").directory(new File(".")).start();
        new ProcessBuilder("hg", "init").directory(dir).start();
        Runtime.getRuntime().exec("git log", null, dir);
    }
}
"#;
    assert_eq!(lines(TEST, reads), Vec::<usize>::new());
}

#[test]
fn a_file_that_handles_the_variables_is_quiet() {
    for handled in [
        r#"builder.environment().remove("GIT_DIR");"#,
        "builder.environment().clear();",
        r#"builder.environment().keySet().removeIf(key -> key.startsWith("GIT_"));"#,
    ] {
        let text = format!("{HELPERS}class Clean {{ void clean(ProcessBuilder builder) {{ {handled} }} }}\n");
        assert_eq!(lines(TEST, &text), Vec::<usize>::new(), "{handled}");
    }
}

#[test]
fn a_command_the_callers_pass_in_is_read_at_the_call() {
    let helper = r#"
class Repo {
    void init() throws Exception {
        command("git", "init", "-q");
        command("git", "add", ".");
    }
    Process command(String... args) throws Exception {
        return new ProcessBuilder(args).directory(root.toFile()).start();
    }
}
"#;
    assert_eq!(lines(TEST, helper), vec![8]);
    assert_eq!(
        lines(
            TEST,
            &helper
                .replace("\"init\", \"-q\"", "\"status\"")
                .replace("\"add\", \".\"", "\"log\"")
        ),
        Vec::<usize>::new()
    );
}

#[test]
fn scopes_own_folders_and_cleared_maps_are_quiet() {
    let quiet = r#"
class Repo {
    void two(File dir) throws Exception {
        { var b = new ProcessBuilder("git", "add", "."); b.start(); }
        { var b = new ProcessBuilder("git", "status"); b.directory(dir).start(); }
        new ProcessBuilder("git", "add", ".").directory(new File(System.getProperty("user.dir"))).start();
    }
}
"#;
    assert_eq!(lines(TEST, quiet), Vec::<usize>::new());
    let cleared = r#"
class Repo {
    void init(File dir, ProcessBuilder other) throws Exception {
        ProcessBuilder b = new ProcessBuilder("git", "init").directory(dir);
        Map<String, String> env = b.environment();
        env.clear();
    }
}
"#;
    assert_eq!(lines(TEST, cleared), Vec::<usize>::new());
}

#[test]
fn later_chains_qualified_lists_and_short_exec_forms_are_reported() {
    let text = r#"
class Repo {
    void run(File dir) throws Exception {
        var b = new ProcessBuilder("git", "init");
        b.redirectErrorStream(true).directory(dir);
        new ProcessBuilder(java.util.List.of("git", "init")).directory(dir).start();
        Runtime.getRuntime().exec("git -C /tmp/repo init");
        Runtime.getRuntime().exec(new String[] {"git", "-C", dir.getPath(), "commit", "-m", "x"});
    }
}
"#;
    assert_eq!(lines(TEST, text), vec![4, 6, 7, 8]);
}

#[test]
fn a_command_given_later_is_read() {
    let text = r#"
class Repo {
    void run(File dir) throws Exception {
        ProcessBuilder b = new ProcessBuilder();
        b.command("git", "init");
        b.directory(dir);
        new ProcessBuilder("git", "status").command("git", "log").directory(dir).start();
    }
}
"#;
    assert_eq!(lines(TEST, text), vec![4]);
}

#[test]
fn a_loop_is_read_from_the_list_it_goes_over() {
    let text = r#"
class Repo {
    @TempDir File dir;
    void run() throws Exception {
        for (String read : List.of("log", "show")) git(read);
    }
    void git(String command) throws Exception {
        new ProcessBuilder("git", command).directory(dir).start();
    }
}
"#;
    assert_eq!(lines(TEST, text), Vec::<usize>::new());
    assert_eq!(lines(TEST, &text.replace("show", "init")), vec![8]);
}

#[test]
fn removing_another_variable_does_not_handle_gits() {
    for removed in [
        r#"b.environment().remove("LANG");"#,
        r#"b.environment().forEach((name, value) -> print(name));"#,
        r#"for (String key : List.of("GIT_AUTHOR_NAME", "GIT_EDITOR")) b.environment().remove(key);"#,
    ] {
        let text = format!("{HELPERS}class Other {{ void x(ProcessBuilder b) {{ {removed} }} }}\n");
        assert_eq!(lines(TEST, &text).len(), 4, "{removed}");
    }
}

#[test]
fn a_runtime_held_in_a_variable_starts_processes_too() {
    let text = r#"
class Repo {
    void run(File dir) throws Exception {
        Runtime runtime = Runtime.getRuntime();
        runtime.exec("git init", null, dir);
        new ProcessBuilder("git", "-C", System.getProperty("user.dir") + "/target/x", "init").start();
        new ProcessBuilder("git", "-C", System.getProperty("user.dir"), "add", ".").start();
    }
}
"#;
    assert_eq!(lines(TEST, text), vec![5, 6]);
}
