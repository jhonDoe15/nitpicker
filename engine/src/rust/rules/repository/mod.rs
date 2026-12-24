//! `no-inherited-git-environment-in-tests` (#5416): test code that runs a writing git command in another folder with
//! the parent environment. Under a git hook `GIT_DIR` wins over the folder, so the write lands in the hook's
//! repository. A file that names git's variables, clears the environment or removes variables it computes is taken to
//! handle them.
mod command;
#[cfg(test)]
mod tests;

use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::git_commands::{classify, handles_git_variables};
use crate::rust::rules::support::{View, in_test, report};
use command::commands;

pub const ID: &str = "no-inherited-git-environment-in-tests";

const MESSAGE: &str = "This test runs git in another folder with the parent environment, so under a git hook GIT_DIR \
                       makes it write to the hook's repository. Call env_remove on every GIT_ variable of the command.";

pub struct InheritedGitEnvironment;

/// Whether `env_remove` is given something other than one name written in place, such as each of a list of variables.
fn removes_computed_names(text: &str) -> bool {
    text.match_indices("env_remove(").any(|(at, call)| !text[at + call.len()..].trim_start().starts_with('"'))
}

fn in_test_folder(path: &str) -> bool {
    path.split(['/', '\\']).any(|folder| folder == "tests")
}

impl crate::engine::FileRule for InheritedGitEnvironment {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let text = &file.text;
        if !text.contains("\"git\"") || text.contains("env_clear") || removes_computed_names(text) || handles_git_variables(text) {
            return;
        }
        let temporary = ["tempdir", "TempDir", "tempfile", "temp_dir()"].iter().any(|word| text.contains(word));
        let view = View::of(file);
        for run in commands(&view) {
            if !in_test_folder(&file.path) && !in_test(&view, run.node) {
                continue;
            }
            let command = classify(&run.words);
            if command.writes_in(temporary) && (run.moved || command.moved) {
                report(&view, run.node, ID, MESSAGE.to_string(), out);
            }
        }
    }
}
