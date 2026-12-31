//! The comments of a file as PMD lists them.
use crate::engine::source::SourceFile;
use crate::engine::tree::Node;
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::tree::text::unicode_unescaped;
use std::ops::Range;

/// The comments of a file: each by itself, and with runs of `///` lines as one, which is how PMD shows them. PMD joins
/// `///` comments on consecutive lines even when code stands between them.
pub struct Comments {
    pub each: Vec<Comment>,
    pub grouped: Vec<Comment>,
}

impl Comments {
    pub fn of(file: &SourceFile) -> Comments {
        let each = each(file);
        let grouped = grouped(file, &each);
        Comments { each, grouped }
    }
}

/// A comment, or a run of `///` lines on consecutive lines, which PMD takes as one.
#[derive(Clone)]
pub struct Comment {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl Comment {
    pub fn is_documentation(&self) -> bool {
        self.text.starts_with("///") || (self.text.starts_with("/**") && !self.text.starts_with("/**/"))
    }
}

/// Every comment by itself, in document order. The text of a `//` comment ends with its line break.
fn each(file: &SourceFile) -> Vec<Comment> {
    let mut found = Vec::new();
    let mut cursor = file.tree.root_node().walk();
    let mut open = vec![file.tree.root_node()];
    while let Some(node) = open.pop() {
        if matches!(node.kind(), "line_comment" | "block_comment") {
            found.push(comment(file, node));
            continue;
        }
        open.extend(node.children(&mut cursor));
    }
    found.sort_by_key(|comment| comment.start);
    found
}

fn comment(file: &SourceFile, node: Node) -> Comment {
    let mut text = unicode_unescaped(file.text_of(node));
    if node.kind() == "line_comment" {
        text.truncate(text.trim_end_matches('\r').len());
        text.push('\n');
    }
    Comment {
        start: node.start_byte(),
        end: node.end_byte(),
        text,
    }
}

fn grouped(file: &SourceFile, each: &[Comment]) -> Vec<Comment> {
    let mut grouped: Vec<Comment> = Vec::new();
    for comment in each {
        let last = grouped.last_mut();
        match last.filter(|last| last.text.starts_with("///") && comment.text.starts_with("///")) {
            Some(last) if breaks(&file.text[last.end..comment.start]) <= 1 => {
                last.end = comment.end;
                last.text.push_str(&comment.text);
            }
            _ => grouped.push(comment.clone()),
        }
    }
    grouped
}

fn breaks(between: &str) -> usize {
    between.matches('\n').count()
}

/// Where the comments written right before a node start: behind the last token before it.
fn leading(ctx: &Ctx, each: &[Comment], node: u32) -> usize {
    let mut from = ctx.tree.nodes[node as usize].start;
    let before = each.partition_point(|comment| comment.start < from);
    for comment in each[..before].iter().rev() {
        let gap = ctx.file.text.get(comment.end..from);
        if !gap.is_some_and(|gap| gap.trim().is_empty()) {
            break;
        }
        from = comment.start;
    }
    from
}

/// The comments that start in a part of the file.
fn within(comments: &[Comment], part: Range<usize>) -> &[Comment] {
    let from = comments.partition_point(|comment| comment.start < part.start);
    let to = comments.partition_point(|comment| comment.start < part.end);
    &comments[from..to.max(from)]
}

/// Declarations that PMD widens to the documentation comment before them. It leaves out packages and compact
/// constructors.
const DOCUMENTED: &[&str] = &[
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
    "EnumConstant",
    "FieldDeclaration",
    "MethodDeclaration",
    "ConstructorDeclaration",
];

impl Comments {
    /// The comments right before a node and inside it, each by itself.
    pub fn around(&self, ctx: &Ctx, node: u32) -> &[Comment] {
        within(
            &self.each,
            leading(ctx, &self.each, node)..ctx.tree.nodes[node as usize].end,
        )
    }

    /// The documentation comment PMD gives a declaration: the last one that starts right before it.
    pub fn documentation(&self, ctx: &Ctx, declaration: u32) -> Option<&Comment> {
        let gap = leading(ctx, &self.each, declaration)..ctx.tree.nodes[declaration as usize].start;
        let mut before = within(&self.grouped, gap).iter().rev();
        before.find(|comment| comment.is_documentation())
    }

    /// PMD's `NodeFindingUtil.findNodeAt`: the innermost node around a place.
    pub fn node_at(&self, ctx: &Ctx, place: usize) -> u32 {
        let starts_before = |node: u32| {
            let written = ctx.tree.nodes[node as usize].start;
            written <= place
                || DOCUMENTED.contains(&ctx.name(node))
                    && self
                        .documentation(ctx, node)
                        .is_some_and(|comment| comment.start <= place)
        };
        let mut found = 0;
        while let Some(&kid) = ctx
            .kids(found)
            .iter()
            .find(|kid| ctx.tree.nodes[**kid as usize].end > place)
            && starts_before(kid)
        {
            found = kid;
        }
        found
    }
}
