//! `boundaryBetween` of the plugin's statement kinds: which structural boundary two statements on different lines
//! meet at, if any.
use crate::typescript::lines::LineTable;
use crate::typescript::rules::support::view::Node;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boundary {
    AfterBlock,
    AfterImports,
    ControlFlow,
    Declaration,
    MultilineBinding,
}

const DECLARATIONS: [&str; 8] = [
    "ClassDeclaration",
    "FunctionDeclaration",
    "TSDeclareFunction",
    "TSEnumDeclaration",
    "TSInterfaceDeclaration",
    "TSModuleDeclaration",
    "TSTypeAliasDeclaration",
    "VariableDeclaration",
];
const CONTROL_FLOW: [&str; 9] = [
    "DoWhileStatement",
    "ForInStatement",
    "ForOfStatement",
    "ForStatement",
    "IfStatement",
    "ReturnStatement",
    "SwitchStatement",
    "TryStatement",
    "WhileStatement",
];
const BLOCK_ENDED: [&str; 6] = [
    "BlockStatement",
    "ClassDeclaration",
    "FunctionDeclaration",
    "TSEnumDeclaration",
    "TSInterfaceDeclaration",
    "TSModuleDeclaration",
];
const COMPACT: [&str; 2] = ["TSTypeAliasDeclaration", "VariableDeclaration"];

pub struct Kinds<'l> {
    pub lines: &'l LineTable,
}

fn inner<'v>(statement: Node<'v>) -> Node<'v> {
    let exported = statement.is("ExportNamedDeclaration") || statement.is("ExportDefaultDeclaration");
    statement.node("declaration").filter(|_| exported).unwrap_or(statement)
}

fn is_import(statement: Node) -> bool {
    statement.is("ImportDeclaration")
}

fn function_name(statement: Node) -> Option<String> {
    let declared = inner(statement);
    let is_function = declared.is("FunctionDeclaration") || declared.is("TSDeclareFunction");
    if !is_function {
        return None;
    }
    declared
        .node("id")
        .and_then(|id| id.name())
        .map(|name| name.into_owned())
}

fn is_overload_pair(previous: Node, next: Node) -> bool {
    let name = function_name(previous);
    inner(previous).is("TSDeclareFunction") && name.is_some() && function_name(next) == name
}

impl Kinds<'_> {
    pub fn is_multiline(&self, node: Node) -> bool {
        self.lines.line(node.start()) != self.lines.line(node.end())
    }

    fn is_declaration(&self, statement: Node) -> bool {
        DECLARATIONS.contains(&inner(statement).kind())
    }

    fn is_compact(&self, statement: Node) -> bool {
        COMPACT.contains(&inner(statement).kind()) && !self.is_multiline(statement)
    }

    fn is_multiline_binding(&self, statement: Node) -> bool {
        inner(statement).is("VariableDeclaration") && self.is_multiline(statement)
    }

    fn declaration_boundary(&self, previous: Node, next: Node, commented: bool) -> Option<Boundary> {
        let declared = self.is_declaration(previous) || self.is_declaration(next);
        let compact = self.is_compact(previous) && self.is_compact(next) && !commented;
        (declared && !compact && !is_overload_pair(previous, next)).then_some(Boundary::Declaration)
    }

    fn top_level_boundary(&self, previous: Node, next: Node, commented: bool) -> Option<Boundary> {
        if is_import(previous) || is_import(next) {
            return (is_import(previous) && !is_import(next)).then_some(Boundary::AfterImports);
        }
        self.declaration_boundary(previous, next, commented)
    }

    fn flow_boundary(&self, previous: Node, next: Node) -> Option<Boundary> {
        let guard = previous.is("IfStatement") && !self.is_multiline(previous);
        if CONTROL_FLOW.contains(&next.kind()) && !guard {
            return Some(Boundary::ControlFlow);
        }
        let kind = inner(previous).kind();
        let ended = CONTROL_FLOW.contains(&kind) || BLOCK_ENDED.contains(&kind);
        (ended && self.is_multiline(previous)).then_some(Boundary::AfterBlock)
    }

    fn nested_boundary(&self, previous: Node, next: Node) -> Option<Boundary> {
        if is_overload_pair(previous, next) {
            return None;
        }
        if self.is_multiline_binding(previous) || self.is_multiline_binding(next) {
            return Some(Boundary::MultilineBinding);
        }
        self.flow_boundary(previous, next)
    }

    pub fn between(&self, previous: Node, next: Node, top_level: bool, commented: bool) -> Option<Boundary> {
        let top = if top_level {
            self.top_level_boundary(previous, next, commented)
        } else {
            None
        };
        if top.is_some() || (top_level && is_import(previous)) {
            return top;
        }
        self.nested_boundary(previous, next)
    }
}
