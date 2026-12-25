//! `countFix` (`fixes/queries/count/count-fix.mts`): the rows whose `length` is read are counted in the database.
mod finders;

use crate::typescript::rules::Context;
use crate::typescript::rules::io_loops::batch::text::spliced;
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::fixes::placement::placed;
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::view::Node;
use finders::{Counted, counted_query};

/// An awaited query, where its rows are read, and what is read from them.
pub struct Site<'v> {
    pub awaited: Node<'v>,
    pub site: Node<'v>,
    pub member: Node<'v>,
}

impl Site<'_> {
    /// The rows are the value of a name that only this member reads.
    fn is_bound(&self) -> bool {
        self.member.node("object") == Some(self.site)
            && self.awaited.parent().is_some_and(|declarator| {
                declarator.is("VariableDeclarator")
                    && declarator.node("init") == Some(self.awaited)
                    && declarator
                        .node("id")
                        .is_some_and(|id| id.is("Identifier") && id.node("typeAnnotation").is_none())
            })
    }
}

fn count_edits(context: &Context, site: &Site, mut inside: Vec<Edit>) -> Option<Vec<Edit>> {
    let (member, awaited) = (site.member, site.awaited);
    if site.is_bound() {
        let rows = text_of(context, member.node("object")?);
        inside.push(Edit::replace(member.start(), member.end(), rows));
        return Some(inside);
    }
    if member.node("object") != Some(awaited) {
        return None;
    }
    let pieces: Vec<((u32, u32), String)> = inside
        .into_iter()
        .map(|edit| ((edit.start, edit.end), edit.text))
        .collect();
    let query = spliced(context.file.text, (awaited.start(), awaited.end()), &pieces);
    Some(vec![Edit::replace(
        member.start(),
        member.end(),
        placed(member, &query),
    )])
}

pub fn count_fix(context: &Context, site: &Site) -> Fixes {
    let member = site.member;
    let reads_length = member.is("MemberExpression")
        && !member.flag("computed")
        && !member.flag("optional")
        && member_name(member).as_deref() == Some("length");
    let call = site.awaited.node("argument").filter(|call| {
        reads_length && call.is("CallExpression") && !has_comment_in(context, member.start(), member.end())
    });
    let suggestion = call.and_then(|call| {
        let Counted { method, edits } = counted_query(context, call)?;
        Some(Suggestion {
            message_id: "useCount".to_string(),
            data: Some(vec![("method".to_string(), method.to_string())]),
            edits: count_edits(context, site, edits)?,
        })
    });
    Fixes {
        fix: Vec::new(),
        suggest: suggestion.into_iter().collect(),
    }
}
