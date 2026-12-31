use crate::rust::tree::{Node, ROOT, RustTree};
use ruff_python_ast::{
    AnyNodeRef, Mod, NodeKind,
    visitor::source_order::{SourceOrderVisitor, TraversalSignal},
};
use ruff_text_size::Ranged;

macro_rules! kinds {
    ($($kind:ident),* $(,)?) => {
        pub const KINDS: &[&str] = &[$(stringify!($kind)),*];

        fn name(kind: NodeKind) -> &'static str {
            match kind { $(NodeKind::$kind => stringify!($kind)),* }
        }
    };
}

kinds! {
    ModModule, ModExpression, StmtFunctionDef, StmtClassDef, StmtReturn,
    StmtDelete, StmtTypeAlias, StmtAssign, StmtAugAssign, StmtAnnAssign,
    StmtFor, StmtWhile, StmtIf, StmtWith, StmtMatch,
    StmtRaise, StmtTry, StmtAssert, StmtImport, StmtImportFrom,
    StmtGlobal, StmtNonlocal, StmtExpr, StmtPass, StmtBreak,
    StmtContinue, StmtIpyEscapeCommand, ExprBoolOp, ExprNamed, ExprBinOp,
    ExprUnaryOp, ExprLambda, ExprIf, ExprDict, ExprSet,
    ExprListComp, ExprSetComp, ExprDictComp, ExprGenerator, ExprAwait,
    ExprYield, ExprYieldFrom, ExprCompare, ExprCall, ExprFString,
    ExprTString, ExprStringLiteral, ExprBytesLiteral, ExprNumberLiteral, ExprBooleanLiteral,
    ExprNoneLiteral, ExprEllipsisLiteral, ExprAttribute, ExprSubscript, ExprStarred,
    ExprName, ExprList, ExprTuple, ExprSlice, ExprIpyEscapeCommand,
    ExceptHandlerExceptHandler, InterpolatedElement, InterpolatedStringLiteralElement,
    PatternMatchValue, PatternMatchSingleton,
    PatternMatchSequence, PatternMatchMapping, PatternMatchClass, PatternMatchStar, PatternMatchAs,
    PatternMatchOr, TypeParamTypeVar, TypeParamTypeVarTuple, TypeParamParamSpec, InterpolatedStringFormatSpec,
    PatternArguments, PatternKeyword, Comprehension, Arguments, Parameters,
    Parameter, ParameterWithDefault, Keyword, Alias, WithItem,
    MatchCase, Decorator, ElifElseClause, TypeParams, FString,
    TString, StringLiteral, BytesLiteral, Identifier,
}

struct Builder<'a> {
    tree: RustTree,
    parent: u32,
    text: &'a str,
}

impl Builder<'_> {
    fn marks(&self, index: usize) -> String {
        let node = &self.tree.nodes[index];
        let mut at = node.start;
        let mut marks = String::new();
        for &child in &node.children {
            let child = &self.tree.nodes[child as usize];
            punctuation(&mut marks, self.text.get(at..child.start).unwrap_or_default());
            at = child.end;
        }
        punctuation(&mut marks, self.text.get(at..node.end).unwrap_or_default());
        for closer in [")", "]", "}"] {
            marks = marks.replace(&format!(",{closer}"), closer);
        }
        marks
    }
}

impl<'a> SourceOrderVisitor<'a> for Builder<'_> {
    fn enter_node(&mut self, n: AnyNodeRef<'a>) -> TraversalSignal {
        let id = self.tree.nodes.len() as u32;
        if self.parent != ROOT {
            self.tree.nodes[self.parent as usize].children.push(id);
        }
        let (start, end) = (n.start().to_usize(), n.end().to_usize());
        self.tree
            .nodes
            .push(Node::unfielded(name(n.kind()), (start, end), self.parent));
        self.tree.last.push(id);
        self.parent = id;
        TraversalSignal::Traverse
    }

    fn leave_node(&mut self, _: AnyNodeRef<'a>) {
        let index = self.parent as usize;
        self.tree.last[index] = self.tree.nodes.len() as u32 - 1;
        let node = &self.tree.nodes[index];
        self.parent = node.parent;
        if node.children.is_empty() {
            return;
        }
        let marks = self.marks(index);
        self.tree.nodes[index].marks = marks;
    }
}

fn punctuation(marks: &mut String, gap: &str) {
    for line in gap.lines() {
        let code = line.split('#').next().unwrap_or_default();
        marks.extend(code.chars().filter(|c| !c.is_whitespace() && *c != '\\'));
    }
}

pub fn build(module: &Mod, text: &str) -> RustTree {
    let lines = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let tree = RustTree {
        nodes: Vec::new(),
        last: Vec::new(),
        lines,
    };
    let mut builder = Builder {
        tree,
        parent: ROOT,
        text,
    };
    builder.visit_mod(module);
    builder.tree
}

pub fn parse(text: &str) -> Result<RustTree, String> {
    let parsed = super::parsed(text)?;
    Ok(build(parsed.syntax(), text))
}

struct Depth(usize);
impl<'a> SourceOrderVisitor<'a> for Depth {
    fn enter_node(&mut self, _: AnyNodeRef<'a>) -> TraversalSignal {
        self.0 += 1;
        if self.0 > crate::engine::guard::NESTING_LIMIT {
            std::panic::panic_any(crate::engine::guard::TooDeep)
        }
        TraversalSignal::Traverse
    }

    fn leave_node(&mut self, _: AnyNodeRef<'a>) {
        self.0 -= 1;
    }
}

pub fn check_depth(module: &Mod) -> Result<(), String> {
    if crate::engine::guard::stopped_too_deep(|| Depth(0).visit_mod(module)) {
        Err(crate::engine::guard::TOO_DEEP.into())
    } else {
        Ok(())
    }
}
