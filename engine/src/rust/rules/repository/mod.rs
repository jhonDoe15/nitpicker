//! `no-inherited-git-environment-in-tests` (#5416): test code that runs a writing git command in another folder with
//! the parent environment. Under a git hook `GIT_DIR` wins over the folder, so the write lands in the hook's
//! repository. A test file or module that names git's variables is taken to handle them.
mod command;
#[cfg(test)]
mod helper_tests;
#[cfg(test)]
mod tests;
mod words;

use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::git_commands::{alternatives, changes_elsewhere, handles_git_variables};
use crate::rust::rules::support::{View, in_test, in_test_folder, report, test_item};
use command::{Built, built, creates};
use regex::Regex;
use std::sync::LazyLock;
use words::Commands;

pub const ID: &str = "no-inherited-git-environment-in-tests";

const MESSAGE: &str = "This test runs git in another folder with the parent environment, so under a git hook GIT_DIR \
                       makes it write to the hook's repository. Call env_remove on every GIT_ variable of the command.";

static TEMPORARY_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(tempfile|tempdir|TempDir|temp_dir|assert_fs)\b").expect("regex"));

/// Reports git commands of tests that may write to the caller's repository.
pub struct InheritedGitEnvironment;

impl crate::engine::FileRule for InheritedGitEnvironment {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains("Command") || !file.text.contains("git") {
            return;
        }
        let view = View::of(file);
        let test_file = in_test_folder(&file.path);
        let creations = view
            .all()
            .filter(|node| view.kind(*node) == "call_expression" && creates(&view, *node));
        let tested: Vec<u32> = creations.filter(|node| test_file || in_test(&view, *node)).collect();
        if tested.is_empty() {
            return;
        }
        let commands = Commands::of(&view);
        for creation in tested {
            let around = test_item(&view, creation)
                .filter(|_| !test_file)
                .map_or(&file.text[..], |item| view.text(item));
            if handles_git_variables(around) {
                continue;
            }
            let changes = |command: &Built, temporary: bool| {
                let lines = alternatives(&commands, &command.words, command.place);
                changes_elsewhere(&lines, command.moved, temporary)
            };
            let built = built(&commands, creation);
            let unspelled = TEMPORARY_FOLDER.is_match(around) && !built.is_empty();
            if built.iter().any(|each| changes(each, false))
                || (unspelled && built.iter().all(|each| changes(each, true)))
            {
                report(&view, creation, ID, MESSAGE.to_string(), out);
            }
        }
    }
}
