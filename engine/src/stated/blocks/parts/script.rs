use super::{Kind, Tree};
use crate::typescript::ParsedFile;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BinaryOperator, Decorator, SwitchCase, TSEnumDeclaration, TSInterfaceDeclaration, TSThisParameter,
    TSType, TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeParameterDeclaration, TSTypeParameterInstantiation,
    TryStatement, UnaryOperator,
};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

enum Step {
    Open(Kind),
    Pass,
    Leave,
}

#[derive(Default)]
struct Reader {
    tree: Tree,
    opened: Vec<bool>,
}

fn range(span: Span) -> std::ops::Range<usize> {
    span.start as usize..span.end as usize
}

fn binary(operator: BinaryOperator) -> Kind {
    match operator {
        BinaryOperator::Addition
        | BinaryOperator::Subtraction
        | BinaryOperator::Multiplication
        | BinaryOperator::Division
        | BinaryOperator::Equality
        | BinaryOperator::Inequality
        | BinaryOperator::StrictEquality
        | BinaryOperator::StrictInequality
        | BinaryOperator::LessThan
        | BinaryOperator::LessEqualThan
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterEqualThan => Kind::Compute,
        _ => Kind::Logic,
    }
}

fn expression(kind: &AstKind) -> Step {
    Step::Open(match kind {
        AstKind::IdentifierReference(_) => Kind::Name,
        AstKind::BindingIdentifier(_) => Kind::Binding,
        AstKind::IdentifierName(_) | AstKind::PrivateIdentifier(_) => Kind::Property,
        AstKind::ThisExpression(_) => Kind::This,
        AstKind::Super(_) => Kind::Super,
        AstKind::StaticMemberExpression(_) | AstKind::PrivateFieldExpression(_) => Kind::Member,
        AstKind::ComputedMemberExpression(_) => Kind::Index,
        AstKind::CallExpression(_) | AstKind::TaggedTemplateExpression(_) => Kind::Call,
        AstKind::NewExpression(_) => Kind::New,
        AstKind::TemplateLiteral(_) => Kind::Template,
        AstKind::AwaitExpression(_)
        | AstKind::ParenthesizedExpression(_)
        | AstKind::ChainExpression(_)
        | AstKind::TSAsExpression(_)
        | AstKind::TSSatisfiesExpression(_)
        | AstKind::TSTypeAssertion(_)
        | AstKind::TSNonNullExpression(_)
        | AstKind::TSInstantiationExpression(_) => Kind::Wrapped,
        AstKind::ArrowFunctionExpression(_) => Kind::Function,
        AstKind::Function(function) if function.is_declaration() => Kind::DeclaredFunction,
        AstKind::Function(_) => Kind::Function,
        AstKind::Class(_) => Kind::Class,
        AstKind::BinaryExpression(written) => binary(written.operator),
        AstKind::LogicalExpression(_) | AstKind::ConditionalExpression(_) | AstKind::PrivateInExpression(_) => {
            Kind::Logic
        }
        AstKind::UnaryExpression(written) => match written.operator {
            UnaryOperator::UnaryNegation => Kind::Minus,
            UnaryOperator::Void => Kind::Void,
            UnaryOperator::Delete => Kind::Delete,
            _ => Kind::Unary,
        },
        AstKind::UpdateExpression(_) => Kind::Update,
        AstKind::AssignmentExpression(written) if written.operator.is_assign() => Kind::Set,
        AstKind::AssignmentExpression(_) => Kind::Change,
        AstKind::ArrayExpression(_)
        | AstKind::ObjectExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::ObjectAssignmentTarget(_) => Kind::List,
        AstKind::ObjectProperty(_) => Kind::Pair,
        AstKind::ObjectPattern(_) | AstKind::ArrayPattern(_) => Kind::Pattern,
        AstKind::JSXElement(_) | AstKind::JSXFragment(_) => Kind::Markup,
        AstKind::BooleanLiteral(_)
        | AstKind::NullLiteral(_)
        | AstKind::NumericLiteral(_)
        | AstKind::StringLiteral(_)
        | AstKind::BigIntLiteral(_)
        | AstKind::RegExpLiteral(_)
        | AstKind::ImportMeta(_)
        | AstKind::NewTarget(_) => Kind::Fixed,
        AstKind::SequenceExpression(_) | AstKind::SpreadElement(_) | AstKind::ImportExpression(_) => Kind::Other,
        _ => return statement(kind),
    })
}

fn statement(kind: &AstKind) -> Step {
    Step::Open(match kind {
        AstKind::VariableDeclaration(_) => Kind::Declaration,
        AstKind::VariableDeclarator(_) => Kind::Declarator,
        AstKind::ExpressionStatement(_) => Kind::Expression,
        AstKind::ReturnStatement(_) => Kind::Return,
        AstKind::ThrowStatement(_) => Kind::Throw,
        AstKind::IfStatement(_) => Kind::If,
        AstKind::ForStatement(_)
        | AstKind::ForInStatement(_)
        | AstKind::ForOfStatement(_)
        | AstKind::WhileStatement(_)
        | AstKind::DoWhileStatement(_) => Kind::Loop,
        AstKind::SwitchStatement(_) => Kind::Switch,
        AstKind::CatchClause(_) => Kind::Catch,
        AstKind::BlockStatement(_) | AstKind::FunctionBody(_) => Kind::Block,
        AstKind::FormalParameters(_) => Kind::Parameters,
        AstKind::LabeledStatement(_) => Kind::Held,
        AstKind::BreakStatement(written) if written.label.is_none() => Kind::Break,
        AstKind::ContinueStatement(written) if written.label.is_none() => Kind::Continue,
        AstKind::BreakStatement(_) | AstKind::ContinueStatement(_) | AstKind::YieldExpression(_) => Kind::Jump,
        AstKind::Directive(_) | AstKind::EmptyStatement(_) | AstKind::DebuggerStatement(_) => Kind::Empty,
        AstKind::LabelIdentifier(_) | AstKind::TemplateElement(_) | AstKind::JSXText(_) => return Step::Leave,
        _ => return Step::Pass,
    })
}

impl Reader {
    fn wrapped(&mut self, kind: Kind, span: Span, read: impl FnOnce(&mut Self)) {
        self.tree.open(kind, range(span));
        read(self);
        self.tree.close();
    }
}

impl<'a> Visit<'a> for Reader {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let step = expression(&kind);
        self.opened.push(matches!(step, Step::Open(_)));
        if let Step::Open(part) = step {
            self.tree.open(part, range(kind.span()));
        }
    }

    fn leave_node(&mut self, _: AstKind<'a>) {
        if self.opened.pop() == Some(true) {
            self.tree.close();
        }
    }

    fn visit_switch_case(&mut self, case: &SwitchCase<'a>) {
        let kind = if case.test.is_some() { Kind::Case } else { Kind::Default };
        self.wrapped(kind, case.span, |reader| {
            if let Some(test) = &case.test {
                reader.wrapped(Kind::Test, test.span(), |reader| reader.visit_expression(test));
            }
            reader.visit_statements(&case.consequent);
        });
    }

    fn visit_try_statement(&mut self, written: &TryStatement<'a>) {
        self.wrapped(Kind::Try, written.span, |reader| {
            reader.visit_block_statement(&written.block);
            if let Some(handler) = &written.handler {
                reader.visit_catch_clause(handler);
            }
            if let Some(last) = &written.finalizer {
                reader.wrapped(Kind::Finally, last.span, |reader| reader.visit_block_statement(last));
            }
        });
    }

    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_ts_type_annotation(&mut self, _: &TSTypeAnnotation<'a>) {}
    fn visit_ts_type_parameter_instantiation(&mut self, _: &TSTypeParameterInstantiation<'a>) {}
    fn visit_ts_type_parameter_declaration(&mut self, _: &TSTypeParameterDeclaration<'a>) {}
    fn visit_ts_this_parameter(&mut self, _: &TSThisParameter<'a>) {}
    fn visit_ts_type_alias_declaration(&mut self, written: &TSTypeAliasDeclaration<'a>) {
        self.tree.leaf(Kind::Other, range(written.span));
    }
    fn visit_ts_interface_declaration(&mut self, written: &TSInterfaceDeclaration<'a>) {
        self.tree.leaf(Kind::Other, range(written.span));
    }
    fn visit_ts_enum_declaration(&mut self, written: &TSEnumDeclaration<'a>) {
        self.tree.leaf(Kind::Other, range(written.span));
    }
    fn visit_decorator(&mut self, _: &Decorator<'a>) {}
}

pub fn read(file: &ParsedFile) -> Tree {
    let mut reader = Reader::default();
    reader.visit_program(file.program);
    reader.tree
}

