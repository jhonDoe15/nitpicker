//! The scopes typescript-eslint's scope manager nests, worked out from where a node sits: which scope a name is
//! read from (`reference.from`), which scope holds each scope (`upper`), and which scope a variable belongs to.
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;

pub const FUNCTIONS: [&str; 5] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
];
const FUNCTION_TYPES: [&str; 5] = [
    "TSFunctionType",
    "TSConstructorType",
    "TSCallSignatureDeclaration",
    "TSConstructSignatureDeclaration",
    "TSMethodSignature",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Global,
    Module,
    Function,
    FunctionExpressionName,
    Class,
    ClassFieldInitializer,
    ClassStaticBlock,
    Block,
    For,
    Switch,
    Catch,
    With,
    TsModule,
    TsEnum,
    Type,
    FunctionType,
    ConditionalType,
    MappedType,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Scope<'v> {
    pub kind: Kind,
    pub block: Node<'v>,
}

impl Scope<'_> {
    /// The scope as a key: its kind and its block.
    pub fn key(&self) -> (Kind, u32) {
        (self.kind, self.block.index)
    }
}

fn lexical(declaration: Option<Node>) -> bool {
    declaration.is_some_and(|declaration| {
        declaration.is("VariableDeclaration") && declaration.text("kind").as_deref() != Some("var")
    })
}

fn holds(parent: Node, key: &str, child: Node) -> bool {
    parent.node(key) == Some(child)
}

fn listed(parent: Node, key: &str, child: Node) -> bool {
    parent.nodes(key).contains(&child)
}

/// The scope `parent` opens around its field `child`, if any.
fn opened<'v>(parent: Node<'v>, child: Node<'v>, module: bool) -> Option<Scope<'v>> {
    let kind = parent.kind();
    let scope = |kind: Kind| Some(Scope { kind, block: parent });
    match kind {
        _ if FUNCTIONS.contains(&kind) => match holds(parent, "id", child) {
            true if kind == "FunctionExpression" => scope(Kind::FunctionExpressionName),
            true => None,
            false => scope(Kind::Function),
        },
        "BlockStatement"
            if parent
                .parent()
                .is_some_and(|holder| FUNCTIONS.contains(&holder.kind()) && holds(holder, "body", parent)) =>
        {
            None
        }
        "BlockStatement" => scope(Kind::Block),
        "ForStatement" if lexical(parent.node("init")) => scope(Kind::For),
        "ForInStatement" | "ForOfStatement" if lexical(parent.node("left")) => scope(Kind::For),
        "SwitchStatement" if !holds(parent, "discriminant", child) => scope(Kind::Switch),
        "CatchClause" => scope(Kind::Catch),
        "WithStatement" if holds(parent, "body", child) => scope(Kind::With),
        "ClassDeclaration" | "ClassExpression" if listed(parent, "decorators", child) => None,
        "ClassDeclaration" if holds(parent, "id", child) => None,
        "ClassDeclaration" | "ClassExpression" => scope(Kind::Class),
        "PropertyDefinition" | "AccessorProperty" if holds(parent, "value", child) => Some(Scope {
            kind: Kind::ClassFieldInitializer,
            block: child,
        }),
        "StaticBlock" => scope(Kind::ClassStaticBlock),
        "TSModuleDeclaration" if holds(parent, "body", child) => scope(Kind::TsModule),
        "TSEnumDeclaration" if !holds(parent, "id", child) => scope(Kind::TsEnum),
        "TSTypeAliasDeclaration" | "TSInterfaceDeclaration"
            if parent.node("typeParameters").is_some() && !holds(parent, "id", child) =>
        {
            scope(Kind::Type)
        }
        "TSMethodSignature" if holds(parent, "key", child) => None,
        _ if FUNCTION_TYPES.contains(&kind) => scope(Kind::FunctionType),
        "TSConditionalType" if !holds(parent, "falseType", child) => scope(Kind::ConditionalType),
        "TSMappedType" => scope(Kind::MappedType),
        _ => None,
    }
    .or_else(|| {
        (kind == "Program").then_some(Scope {
            kind: if module { Kind::Module } else { Kind::Global },
            block: parent,
        })
    })
}

/// The scopes of one file.
#[derive(Clone, Copy)]
pub struct Tree {
    pub module: bool,
}

impl Tree {
    /// The innermost scope around a node that does not open a scope of its own: `reference.from` for a name.
    pub fn scope_of<'v>(&self, node: Node<'v>) -> Scope<'v> {
        self.outside(node, None)
    }

    fn outside<'v>(&self, node: Node<'v>, skipped: Option<Node<'v>>) -> Scope<'v> {
        let mut child = node;
        for parent in node.ancestors() {
            if let Some(scope) = opened(parent, child, self.module).filter(|scope| Some(scope.block) != skipped) {
                return scope;
            }
            child = parent;
        }
        Scope {
            kind: if self.module { Kind::Module } else { Kind::Global },
            block: node,
        }
    }

    /// `scope.upper`.
    pub fn upper<'v>(&self, scope: Scope<'v>) -> Option<Scope<'v>> {
        match scope.kind {
            Kind::Global => None,
            Kind::Module => Some(Scope {
                kind: Kind::Global,
                block: scope.block,
            }),
            Kind::Function if scope.block.is("FunctionExpression") && scope.block.node("id").is_some() => Some(Scope {
                kind: Kind::FunctionExpressionName,
                block: scope.block,
            }),
            _ => Some(self.outside(scope.block, Some(scope.block))),
        }
    }

    /// `variable.scope.variableScope` around a node: the function, class field initializer, static block, namespace
    /// or program a `var` belongs to.
    pub fn variable_scope<'v>(&self, node: Node<'v>) -> Scope<'v> {
        let mut scope = self.scope_of(node);
        while !matches!(
            scope.kind,
            Kind::Function
                | Kind::ClassFieldInitializer
                | Kind::ClassStaticBlock
                | Kind::TsModule
                | Kind::Module
                | Kind::Global
        ) {
            scope = self.upper(scope).expect("variable scope");
        }
        scope
    }

    /// `variable.scope`, from the variable's first definition.
    pub fn of_definition<'v>(&self, def: &Def<'v>) -> Scope<'v> {
        let node = def.node;
        match def.kind {
            DefKind::Variable if node.parent().is_some_and(|declaration| !lexical(Some(declaration))) => {
                self.variable_scope(node)
            }
            DefKind::Variable => self.scope_of(def.name),
            DefKind::Parameter if FUNCTIONS.contains(&node.kind()) => Scope {
                kind: Kind::Function,
                block: node,
            },
            DefKind::FunctionName if node.is("FunctionExpression") => Scope {
                kind: Kind::FunctionExpressionName,
                block: node,
            },
            DefKind::ClassName if node.is("ClassExpression") => Scope {
                kind: Kind::Class,
                block: node,
            },
            DefKind::CatchClause => Scope {
                kind: Kind::Catch,
                block: node,
            },
            DefKind::ImportBinding if !node.is("TSImportEqualsDeclaration") => self.scope_of(node),
            _ => self.scope_of(def.name),
        }
    }
}
