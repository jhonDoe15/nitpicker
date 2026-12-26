use super::InheritedGitEnvironment;
use crate::rust::rules::lines;

fn reported(body: &str) -> Vec<usize> {
    lines(&InheritedGitEnvironment, "crate/tests/repo.rs", body)
}

fn in_function(statements: &str) -> Vec<usize> {
    reported(&format!("fn build(dir: &Path, other: &str) {{ {statements} }}\n"))
}

#[test]
fn a_write_in_another_folder_with_the_inherited_environment_is_reported() {
    for statements in [
        r#"Command::new("git").args(["init"]).current_dir(dir).output().unwrap();"#,
        r#"std::process::Command::new("git").arg("commit").arg("-m").arg(other).current_dir(&dir).status();"#,
        r#"Command::new("git").arg("-C").arg(dir).args(["add", "."]).output();"#,
        r#"Command::new("git").args(["init", other]).output();"#,
        r#"Command::new("git").args(vec!["tag", "v1"]).current_dir(dir).env("LANG", "C").output();"#,
        r#"let mut cmd = Command::new("git"); cmd.current_dir(dir); cmd.args(&["add", "."]); cmd.output();"#,
        r#"let args = ["add", "."]; Command::new("git").args(args).current_dir(dir).output();"#,
        r#"assert!(Command::new("git").args(["init"]).current_dir(dir).status().unwrap().success());"#,
        r#"Command::new("sh").arg("-c").arg("git init && git add .").current_dir(dir).output();"#,
        r#"Command::new("git").args(["init"]).current_dir(dir).env("GIT_AUTHOR_NAME", "a").output();"#,
    ] {
        assert_eq!(in_function(statements), [1], "{statements}");
    }
}

#[test]
fn reads_the_own_folder_and_cleaned_environments_pass() {
    for statements in [
        r#"Command::new("git").args(["status"]).current_dir(dir).output();"#,
        r#"Command::new("git").args(["clone", other, "."]).current_dir(dir).output();"#,
        r#"Command::new("git").args(["init"]).output();"#,
        r#"Command::new("git").args(["init", "--bare", other]).output();"#,
        r#"Command::new("git").args(["init"]).current_dir(".").output();"#,
        r#"Command::new("git").args(["add", "."]).current_dir(env!("CARGO_MANIFEST_DIR")).output();"#,
        r#"let root = std::env::current_dir().unwrap();
        Command::new("git").args(["add"]).current_dir(&root).output();"#,
        r#"Command::new("git").args(["init"]).current_dir(dir).env_clear().output();"#,
        r#"let mut cmd = Command::new("git"); cmd.args(["init"]).current_dir(dir); for name in NAMES {
        cmd.env_remove(name); } cmd.output();"#,
        r#"let mut cmd = Command::new("git"); cmd.args(["init"]).current_dir(dir); scrub(&mut cmd); cmd.output();"#,
        r#"isolated(Command::new("git").args(["init"]).current_dir(dir)).output();"#,
        r#"Command::new("git").args(["init"]).current_dir(dir).env("GIT_DIR", other).output();"#,
        r#"Command::new("git").arg(other).current_dir(dir).output();"#,
        r#"Command::new("hg").args(["init"]).current_dir(dir).output();"#,
        r#"Other::new("git").args(["init"]).current_dir(dir).output();"#,
    ] {
        assert_eq!(in_function(statements), [0usize; 0], "{statements}");
    }
}

#[test]
fn a_helper_is_judged_by_what_the_file_passes_to_it() {
    let helper =
        "fn git(dir: &Path, args: &[&str]) { Command::new(\"git\").args(args).current_dir(dir).output().unwrap(); }\n";
    assert_eq!(
        reported(&format!(
            "{helper}fn t(d: &Path) {{ git(d, &[\"log\"]); git(d, &[\"commit\"]); }}\n"
        )),
        [1]
    );
    assert_eq!(
        reported(&format!("{helper}fn t(d: &TempDir) {{ git(d, &[\"log\"]); }}\n")),
        [0usize; 0]
    );
    assert_eq!(reported(&format!("use tempfile::TempDir;\n{helper}")), [2]);
    assert_eq!(reported(helper), [0usize; 0]);
    let method = "impl Repo { fn git(&self, args: &[&str]) { \
        Command::new(\"git\").args(args).current_dir(&self.dir).output(); }\n\
         fn add(&self) { self.git(&[\"add\", \".\"]); } }\n";
    assert_eq!(reported(method), [1]);
    let closure = "fn t(d: &Path) { let git = |args: &[&str]| { \
        Command::new(\"git\").args(args).current_dir(d).output() };\n git(&[\"init\"]); }\n";
    assert_eq!(reported(closure), [1]);
    let program = "fn run(program: &str, args: &[&str], d: &Path) { \
        Command::new(program).args(args).current_dir(d).output(); }\nfn t(d: &Path) { run(\"cargo\", &[\"init\"], \
        d); run(\"git\", &[\"status\"], d); }\n";
    assert_eq!(reported(program), [0usize; 0]);
    assert_eq!(reported(&program.replace("status", "init")), [1]);
    let deeper = "fn commit(d: &Path) { git(d, &[\"commit\"]); }\nfn git(d: &Path, args: &[&str]) { run(d, args); }\n\
        fn run(d: &Path, args: &[&str]) { Command::new(\"git\").args(args).current_dir(d).output(); }\n";
    assert_eq!(reported(deeper), [3]);
}

#[test]
fn a_command_imported_under_another_name_is_followed() {
    let renamed = "use std::process::Command as StdCommand;\n\
        fn t(d: &Path) { StdCommand::new(\"git\").arg(\"init\").current_dir(d).output(); }\n";
    assert_eq!(reported(renamed), [2]);
    assert_eq!(
        reported(&renamed.replace("std::process::Command as StdCommand", "crate::StdCommand")),
        [0usize; 0]
    );
}

#[test]
fn a_command_a_helper_of_the_file_runs_or_hands_out_is_followed() {
    let run = "fn run(cmd: &mut Command) { cmd.status(); }\n\
        fn t(d: &Path) { run(Command::new(\"git\").args([\"init\"]).current_dir(d)); }\n";
    assert_eq!(reported(run), [2]);
    assert_eq!(
        reported(&run.replace("cmd.status()", "cmd.env_remove(NAME).status()")),
        [0usize; 0]
    );
    let made = "fn git(d: &Path) -> Command { let mut c = Command::new(\"git\"); c.arg(\"init\").current_dir(d); c }\n";
    assert_eq!(reported(made), [1]);
    assert_eq!(reported(&format!("pub {made}")), [0usize; 0]);
    let grown = "fn git(d: &Path) -> Command { let mut c = Command::new(\"git\"); c.current_dir(d); c }\n\
        fn t(d: &Path) { git(d).arg(\"log\").output(); git(d).arg(\"add\").output(); }\n";
    assert_eq!(reported(grown), [1]);
    assert_eq!(reported(&grown.replace("\"add\"", "\"status\"")), [0usize; 0]);
    let list = "fn run(d: &Path, args: &[&str]) { git(d).args(args).output(); }\n\
        fn git(d: &Path) -> Command { Command::new(\"git\").current_dir(d) }\n\
        fn t(d: &Path) { run(d, &[\"init\"]); }\n";
    assert_eq!(reported(list), [2]);
}

#[test]
fn only_test_code_is_judged_and_only_test_code_handles_the_variables() {
    let call = "Command::new(\"git\").args([\"init\"]).current_dir(dir).output();";
    let plain = format!("fn build(dir: &Path) {{ {call} }}\n");
    assert_eq!(lines(&InheritedGitEnvironment, "src/repo.rs", &plain), [0usize; 0]);
    let tests = format!(
        "fn a(c: &mut Command) {{ c.env_remove(\"GIT_DIR\"); }}\n#[cfg(test)]\nmod tests {{\n\
             fn b(dir: &Path) {{ {call} }}\n}}\n"
    );
    assert_eq!(lines(&InheritedGitEnvironment, "src/repo.rs", &tests), [4]);
}

#[test]
fn loops_are_read_from_the_list_they_go_over() {
    let git = "fn a(d: &Path, x: &str) { Command::new(\"git\").arg(x).current_dir(d).output(); }\n";
    let over = |words: &str| {
        reported(&format!(
            "{git}fn t(dir: &TempDir) {{ for each in {words} {{ a(dir, each); }} }}\n"
        ))
    };
    assert_eq!(over("[\"log\", \"show\"]"), [0usize; 0]);
    assert_eq!(over("[\"log\", \"init\"]"), [1]);
    let lists = "fn t(d: &Path) { for args in [vec![\"init\"], vec![\"add\", \".\"]] {\n\
         Command::new(\"git\").args(args).current_dir(d).output(); } }\n";
    assert_eq!(reported(lists), [2]);
}

#[test]
fn a_helper_called_through_many_others_is_not_guessed() {
    let deep = |helpers: usize, command: &str| {
        let git = "fn h0(d: &TempDir, x: &str) { Command::new(\"git\").arg(x).current_dir(d).output(); }\n";
        let hand = |at: usize| format!("fn h{}(d: &TempDir, x: &str) {{ h{at}(d, x) }}\n", at + 1);
        let hands: String = (0..helpers).map(hand).collect();
        reported(&format!(
            "{git}{hands}fn t(d: &TempDir) {{ h{helpers}(d, \"{command}\"); }}\n"
        ))
    };
    assert_eq!(deep(4, "init"), [1]);
    assert_eq!(deep(4, "status"), [0usize; 0]);
    assert_eq!(deep(9, "status"), [0usize; 0]);
}

#[test]
fn repeated_calls_of_nested_helpers_stay_cheap() {
    let many = |call: &str| format!("{call};").repeat(300);
    let nested = format!(
        "fn a(d: &Path, x: &str) {{ Command::new(\"git\").arg(x).current_dir(d).output(); }}\n\
            fn b(d: &Path, x: &str) {{ {} }}\nfn c(d: &Path, x: &str) {{ {} }}\nfn t(d: &Path) {{ {} }}\n",
        many("a(d, x)"),
        many("b(d, x)"),
        many("c(d, \"init\")")
    );
    let start = std::time::Instant::now();
    assert_eq!(reported(&nested), [1]);
    assert!(start.elapsed().as_secs() < 20);
}

#[test]
fn only_what_may_take_git_variables_out_cleans_a_command() {
    for (call, found) in [
        (".env_remove(\"RUST_LOG\")", vec![1]),
        (".env_remove(name)", vec![]),
        (".isolated()", vec![]),
        (".stdin(Stdio::null())", vec![1]),
    ] {
        let statement = format!("Command::new(\"git\").arg(\"init\").current_dir(dir){call}.output();");
        assert_eq!(in_function(&statement), found, "{call}");
    }
    assert_eq!(
        in_function("Command::new(\"git\").args([\"-C\", env!(\"CARGO_MANIFEST_DIR\"), \"fetch\"]).output();"),
        [0usize; 0]
    );
}

#[test]
fn a_list_that_grows_is_read_with_what_it_gains() {
    let grown = |first: &str| {
        format!(
            "fn git(d: &Path, a: &[&str]) {{ Command::new(\"git\").args(a).current_dir(d).output(); }}\n\
             fn t(d: &TempDir) {{ let mut a = vec![{first}]; a.push(\"-1\"); git(d, &a); }}\n"
        )
    };
    assert_eq!(reported(&grown("\"log\"")), [0usize; 0]);
    assert_eq!(reported(&grown("\"stash\"")), [1]);
}

#[test]
fn printing_a_command_and_retrying_it_in_a_closure_keep_its_environment() {
    let printed = "let mut c = Command::new(\"git\"); c.arg(\"init\").current_dir(dir); \
                   println!(\"{:?}\", c); c.output();";
    assert_eq!(in_function(printed), [1]);
    assert_eq!(
        in_function("Command::new(\"git\").arg(\"init\").current_dir(dir).ok();"),
        [1]
    );
    let retried = |command: &str| {
        format!(
            "fn git(d: &Path, a: &[&str]) {{ retry(|| Command::new(\"git\").args(a).current_dir(d).status()); }}\n\
             fn t(d: &TempDir) {{ git(d, &[\"{command}\"]); }}\n"
        )
    };
    assert_eq!(reported(&retried("log")), [0usize; 0]);
    assert_eq!(reported(&retried("init")), [1]);
}

#[test]
fn a_folder_named_from_the_package_folder_is_another_one() {
    for folder in [
        "concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../scratch\")",
        "current_dir().unwrap().join(\"fix\")",
    ] {
        let statement = format!("Command::new(\"git\").arg(\"-C\").arg({folder}).arg(\"init\").output();");
        assert_eq!(in_function(&statement), [1], "{folder}");
    }
}
