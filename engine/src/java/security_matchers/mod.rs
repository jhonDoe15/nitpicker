//! `SpringSecurityShadowedMatcher` (#5014): the first matching authorization rule wins, so a rule whose paths an
//! earlier rule of the same chain already matches, with another access, never applies.
mod access;
mod entries;
mod patterns;
mod values;

use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::report;
use crate::java::types::project::JavaProject;
use crate::java::wiring::in_main;
use entries::{Entry, always_before, entry_of};
use patterns::covers;
use values::Constants;

pub const ID: &str = "SpringSecurityShadowedMatcher";

pub struct SpringSecurityShadowedMatcher;

fn shadow<'e, 't>(earlier: &'e [Entry<'t>], later: &Entry<'t>) -> Option<(&'e Entry<'t>, &'e str, String)> {
    earlier.iter().find_map(|first| {
        let same_chain = first.registry == later.registry && always_before(first.at, later.at);
        let same_method = first.method.is_none() || first.method == later.method;
        if !same_chain || !same_method || !first.access.differs(&later.access) {
            return None;
        }
        first.patterns.iter().find_map(|broad| {
            // An Ant matcher takes a path as written; the others may also take it with a trailing slash or suffix.
            let exact_only = first.matcher == "antMatchers" && later.matcher != "antMatchers" && !broad.ends_with("**");
            let narrow = later
                .patterns
                .iter()
                .find(|narrow| !exact_only && covers(broad, narrow))?;
            Some((first, broad.as_str(), narrow.clone()))
        })
    })
}

impl FileRule for SpringSecurityShadowedMatcher {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !file.text.contains("Matchers") || !in_main(project, &file.path) {
            return;
        }
        let constants = Constants::of(file);
        let mut found = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() == "method_invocation" {
                found.extend(entry_of(file, &constants, node));
            }
        });
        found.sort_by_key(|entry| entry.at.start_byte());
        for (at, later) in found.iter().enumerate() {
            let Some((first, broad, narrow)) = shadow(&found[..at], later) else {
                continue;
            };
            let message = format!(
                "The `{}` rule for `{narrow}` never applies: the earlier `{}(\"{broad}\").{}` already matches that path, \
                 and the first match wins. Put the narrower rule first.",
                later.written, first.matcher, first.written
            );
            report(out, file, later.at, ID, message);
        }
    }
}
