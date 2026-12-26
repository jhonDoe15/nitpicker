use super::InheritedGitEnvironment;
use crate::rust::rules::lines;

fn found(path: &str, text: &str) -> Vec<usize> {
    lines(&InheritedGitEnvironment, path, text)
}

const HELPERS: &str = r#"
fn chained(dir: &Path) {
    Command::new("git").args(["init", "-b", "main"]).current_dir(dir).output().unwrap();
}
fn bound(dir: &Path) {
    let mut command = std::process::Command::new("git");
    command.current_dir(dir);
    command.args(&["commit", "-m", "first"]).status().unwrap();
}
fn any(dir: &TempDir, args: &[&str]) {
    Command::new("git").args(args).current_dir(dir.path()).output().unwrap();
}
fn flag(dir: &str) {
    Command::new("git").arg("-C").arg(dir).arg("add").arg(".").status().unwrap();
}
"#;

#[test]
fn writes_in_another_folder_with_the_parent_environment_are_reported() {
    assert_eq!(found("tests/common/mod.rs", HELPERS), vec![3, 6, 11, 14]);
    let inline = format!("#[cfg(test)]\nmod tests {{{HELPERS}}}");
    assert_eq!(found("src/repo.rs", &inline).len(), 4);
}

#[test]
fn production_code_and_reads_are_quiet() {
    assert_eq!(found("src/repo.rs", HELPERS), Vec::<usize>::new());
    let reads = r#"
fn head(dir: &Path) {
    Command::new("git").args(["rev-parse", "HEAD"]).current_dir(dir).output().unwrap();
    Command::new("git").args(["status"]).current_dir(dir).output().unwrap();
    Command::new("git").args(["add", "."]).output().unwrap();
    Command::new("git").args(["add", "."]).current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
    Command::new("hg").args(["init"]).current_dir(dir).output().unwrap();
}
"#;
    assert_eq!(found("tests/repo.rs", reads), Vec::<usize>::new());
}

#[test]
fn a_file_that_handles_the_variables_is_quiet() {
    for handled in [r#"c.env_remove("GIT_DIR");"#, r#"if key.starts_with("GIT_") {}"#] {
        let text = format!("{HELPERS}fn clean(c: &mut Command) {{ {handled} }}\n");
        assert_eq!(found("tests/repo.rs", &text), Vec::<usize>::new(), "{handled}");
    }
    let author = format!("{HELPERS}fn named(c: &mut Command) {{ c.env(\"GIT_AUTHOR_NAME\", \"a\"); }}\n");
    assert_eq!(found("tests/repo.rs", &author).len(), 4);
}

#[test]
fn a_command_given_to_a_function_that_cleans_it_is_quiet() {
    for handled in ["c.env_clear();", "for name in VARS { c.env_remove(name); }"] {
        let clean = format!("fn clean(c: &mut Command) {{ {handled} }}\n");
        let made = "fn t(d: &Path) { let mut c = Command::new(\"git\"); c.arg(\"init\").current_dir(d); clean(&mut \
            c); c.output(); }\n";
        assert_eq!(
            found("tests/repo.rs", &format!("{clean}{made}")),
            Vec::<usize>::new(),
            "{handled}"
        );
        assert_eq!(
            found("tests/repo.rs", &format!("{clean}{HELPERS}")).len(),
            4,
            "{handled}"
        );
    }
}

#[test]
fn a_rebound_name_and_the_package_folder_are_told_apart() {
    let rebound = r#"
fn two(dir: &Path) {
    let mut c = Command::new("git");
    c.arg("add").output();
    let mut c = Command::new("git");
    c.current_dir(dir).arg("status");
}
"#;
    assert_eq!(found("tests/repo.rs", rebound), Vec::<usize>::new());
    let own = r#"
const ROOT: &str = env!("CARGO_MANIFEST_DIR");
fn add() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    Command::new("git").args(["add", "."]).current_dir(ROOT).output().unwrap();
    Command::new("git").args(["add", "."]).current_dir(root).output().unwrap();
    Command::new("git").args(["add", "."]).current_dir(Path::new(".")).output().unwrap();
    Command::new("git").args(["add", "."]).current_dir(std::env::current_dir().unwrap()).output().unwrap();
}
"#;
    assert_eq!(found("tests/repo.rs", own), Vec::<usize>::new());
}
