//! `GitWithInheritedEnvironmentInTest` (#5416): test code that runs a writing git command in another folder with the
//! parent environment. Under a git hook `GIT_DIR` wins over the folder, so the write lands in the hook's repository.
//! A file that names git's variables, or takes variables out of a builder's environment, is taken to handle them.
mod builder;
mod command;
mod exec;
mod helpers;
#[cfg(test)]
mod tests;

use super::helpers::report;
use super::serial_fixtures::{in_test_source_set, is_test_source};
use crate::engine::source::{SourceFile, walk};
use crate::engine::{FileRule, finding::Finding};
use crate::git_commands::{Word, alternatives, changes_elsewhere, handles_git_variables};
use builder::{built, changes_an_environment};
use command::Commands;
use exec::started;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

pub const ID: &str = "GitWithInheritedEnvironmentInTest";

const MESSAGE: &str = "This test runs git in another folder with the parent environment, so under a git hook GIT_DIR \
                       makes it write to the hook's repository. Remove every GIT_ variable from the process's \
                       environment().";

static TEMPORARY_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"@TempDir\b|\b(createTempDirectory|createTempDir|TemporaryFolder)\b|java\.io\.tmpdir").expect("regex")
});

pub struct GitWithInheritedEnvironmentInTest;

impl FileRule for GitWithInheritedEnvironmentInTest {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let text = &file.text;
        if !(is_test_source(&file.path) || in_test_source_set(&file.path)) || !text.contains("git") {
            return;
        }
        if handles_git_variables(text) || !(text.contains("ProcessBuilder") || text.contains("getRuntime")) {
            return;
        }
        let commands = Commands::of(file);
        if changes_an_environment(&commands) {
            return;
        }
        let temporary = TEMPORARY_FOLDER.is_match(text);
        let writes = |words: &[Word], at: Node, moved: bool| {
            changes_elsewhere(&alternatives(&commands, words, at), moved, temporary)
        };
        walk(file.tree.root_node(), |node| {
            let found = match node.kind() {
                "object_creation_expression" if creates_builder(file, node) => built(&commands, node)
                    .is_some_and(|builder| writes(&commands.words(builder.command), builder.command, builder.moved)),
                "method_invocation" => {
                    started(&commands, node).is_some_and(|(words, moved)| writes(&words, node, moved))
                }
                _ => false,
            };
            if found {
                report(out, file, node, ID, MESSAGE.to_string());
            }
        });
    }
}

fn creates_builder(file: &SourceFile, node: Node) -> bool {
    node.child_by_field_name("type")
        .is_some_and(|created| matches!(file.text_of(created), "ProcessBuilder" | "java.lang.ProcessBuilder"))
}
