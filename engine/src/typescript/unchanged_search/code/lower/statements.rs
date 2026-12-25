use super::super::types::{self, Declared};
use super::super::{From, How, Id, Kind, Literal, Part, Role, Source, Turns};
use super::{Builder, annotation};
use oxc_ast::ast::{Declaration, Expression, ForStatementInit, ForStatementLeft, Statement, VariableDeclaration};
use oxc_ast::ast::{TSInterfaceHeritage, TSNamespaceDeclarationBody, VariableDeclarator};
use oxc_span::{GetSpan, Span};

/// The module that `require('...')` names.
fn required(init: Option<&Expression>) -> Option<String> {
    let Expression::CallExpression(call) = init?.get_inner_expression() else {
        return None;
    };
    let named = matches!(&call.callee, Expression::Identifier(name) if name.name == "require");
    match call.arguments.first().filter(|_| named)?.as_expression()? {
        Expression::StringLiteral(source) => source.value.as_str().map(str::to_string),
        _ => None,
    }
}

fn heritage(heritage: &TSInterfaceHeritage) -> types::Type {
    types::Type::Named(types::name_of(&heritage.type_name), Vec::new())
}

impl Builder<'_> {
    pub fn statements(&mut self, statements: &[Statement]) -> Vec<Id> {
        statements.iter().map(|statement| self.statement(statement)).collect()
    }

    fn block(&mut self, statements: &[Statement], span: Span) -> Id {
        let body = self.statements(statements);
        self.add(Kind::List(body), span)
    }

    fn declarator(&mut self, declarator: &VariableDeclarator) -> Id {
        let init = declarator.init.as_ref().map(|init| self.expression(init));
        let plain = declarator.id.get_binding_identifier();
        if let (Some(name), Some(Kind::Function(function))) = (plain, init.map(|init| &self.module.nodes[init].kind)) {
            let function = *function;
            self.module.functions[function].name = Some(name.name.to_string());
        }
        let bound = self.pattern(&declarator.id, init.map(From::Value));
        if let Some(symbol) = plain.and_then(Self::bound) {
            self.module.symbols[symbol].written = annotation(declarator.type_annotation.as_deref());
        }
        if let Some(source) = required(declarator.init.as_ref()) {
            for symbol in &bound.symbols {
                let named = &mut self.module.symbols[*symbol];
                let imported = match named.sources.first().map(|source| source.path.as_slice()) {
                    Some([Part::Named(name)]) => Some(name.clone()),
                    _ => None,
                };
                named.role = Role::Import(source.clone(), imported);
            }
        }
        let id = self.add(
            Kind::Declare {
                init,
                defaults: bound.defaults,
            },
            declarator.span,
        );
        for symbol in bound.symbols {
            if self.module.symbols[symbol].start < declarator.span.start {
                self.module.symbols[symbol].assigned.push(id);
            }
        }
        id
    }

    fn variables(&mut self, variables: &VariableDeclaration) -> Id {
        let declared = variables
            .declarations
            .iter()
            .map(|each| self.declarator(each))
            .collect();
        self.add(Kind::List(declared), variables.span)
    }

    /// The variables a `for (x of list)` loop sets on every turn, and the code that does it.
    fn left(&mut self, left: &ForStatementLeft, from: From) -> (Vec<usize>, Vec<Id>) {
        match left {
            ForStatementLeft::VariableDeclaration(variables) => {
                let each = variables.declarations.iter();
                (
                    Vec::new(),
                    each.flat_map(|each| self.pattern(&each.id, Some(from)).defaults)
                        .collect(),
                )
            }
            other => {
                let (mut written, mut before) = (Vec::new(), Vec::new());
                if let Some(target) = other.as_assignment_target() {
                    let target = self.target(target, Some(from), &mut written);
                    let value = self.other(left.span());
                    before.push(self.add(
                        Kind::Assign {
                            target,
                            value,
                            how: How::Set,
                        },
                        left.span(),
                    ));
                }
                (written, before)
            }
        }
    }

    fn turning(
        &mut self,
        turns: Turns,
        body: &Statement,
        (written, mut before): (Vec<usize>, Vec<Id>),
        span: Span,
    ) -> Id {
        let mut body = self.statement(body);
        if !before.is_empty() {
            before.push(body);
            body = self.add(Kind::List(before), span);
        }
        let id = self.add(Kind::Loop { turns, body }, span);
        for symbol in written {
            self.module.symbols[symbol].assigned.push(id);
        }
        id
    }

    pub fn statement(&mut self, statement: &Statement) -> Id {
        let span = statement.span();
        let kind = match statement {
            Statement::ExpressionStatement(written) => return self.expression(&written.expression),
            Statement::BlockStatement(block) => Kind::List(self.statements(&block.body)),
            Statement::ReturnStatement(back) => {
                Kind::Return(back.argument.as_ref().map(|argument| self.expression(argument)))
            }
            Statement::ThrowStatement(thrown) => Kind::Throw(self.expression(&thrown.argument)),
            Statement::IfStatement(branch) => Kind::If {
                test: self.expression(&branch.test),
                yes: self.statement(&branch.consequent),
                no: branch.alternate.as_ref().map(|other| self.statement(other)),
            },
            Statement::ForOfStatement(each) => {
                let list = self.expression(&each.right);
                let written = self.left(&each.left, From::Element(list));
                return self.turning(
                    Turns::Of {
                        list,
                        waits: each.r#await,
                    },
                    &each.body,
                    written,
                    span,
                );
            }
            Statement::ForInStatement(each) => {
                let object = self.expression(&each.right);
                let written = self.left(&each.left, From::Key(object));
                return self.turning(Turns::In { object }, &each.body, written, span);
            }
            Statement::ForStatement(each) => {
                let start = each.init.as_ref().map(|init| match init {
                    ForStatementInit::VariableDeclaration(variables) => self.variables(variables),
                    other => match other.as_expression() {
                        Some(expression) => self.expression(expression),
                        None => self.other(init.span()),
                    },
                });
                let test = each.test.as_ref().map(|test| self.expression(test));
                let step = each.update.as_ref().map(|step| self.expression(step));
                return self.turning(Turns::Test { start, test, step }, &each.body, Default::default(), span);
            }
            Statement::WhileStatement(each) => {
                let test = Some(self.expression(&each.test));
                return self.turning(
                    Turns::Test {
                        start: None,
                        test,
                        step: None,
                    },
                    &each.body,
                    Default::default(),
                    span,
                );
            }
            Statement::DoWhileStatement(each) => {
                let test = Some(self.expression(&each.test));
                return self.turning(
                    Turns::Test {
                        start: None,
                        test,
                        step: None,
                    },
                    &each.body,
                    Default::default(),
                    span,
                );
            }
            Statement::SwitchStatement(choice) => {
                let on = self.expression(&choice.discriminant);
                let cases = choice.cases.iter().map(|case| {
                    let test = case.test.as_ref().map(|test| self.expression(test));
                    (test, self.block(&case.consequent, case.span))
                });
                Kind::Switch {
                    on,
                    cases: cases.collect(),
                }
            }
            Statement::TryStatement(attempt) => Kind::Try {
                body: self.block(&attempt.block.body, attempt.block.span),
                catch: attempt.handler.as_ref().map(|handler| {
                    let caught = handler.param.as_ref();
                    let caught = caught.map(|caught| self.pattern(&caught.pattern, Some(From::Unknown)));
                    let mut body = caught.unwrap_or_default().defaults;
                    body.extend(self.statements(&handler.body.body));
                    self.add(Kind::List(body), handler.span)
                }),
                last: attempt.finalizer.as_ref().map(|last| self.block(&last.body, last.span)),
            },
            Statement::BreakStatement(leave) => Kind::Leave {
                again: false,
                label: leave.label.as_ref().map(|label| label.name.to_string()),
            },
            Statement::ContinueStatement(leave) => Kind::Leave {
                again: true,
                label: leave.label.as_ref().map(|label| label.name.to_string()),
            },
            Statement::LabeledStatement(labeled) => Kind::Labeled {
                label: labeled.label.name.to_string(),
                body: self.statement(&labeled.body),
            },
            Statement::WithStatement(_) => Kind::Unread(Vec::new()),
            Statement::ExportDefaultDeclaration(export) => return self.default_export(export),
            Statement::ExportDeclaration(export) => return self.exported(&export.declaration),
            other => match other.as_declaration() {
                Some(declaration) => return self.declaration(declaration),
                None => return self.linked(other),
            },
        };
        self.add(kind, span)
    }

    pub fn nothing(&mut self, span: Span) -> Id {
        self.add(Kind::Nothing, span)
    }

    pub fn declaration(&mut self, declaration: &Declaration) -> Id {
        let span = declaration.span();
        match declaration {
            Declaration::VariableDeclaration(variables) => return self.variables(variables),
            Declaration::FunctionDeclaration(function) if function.body.is_some() => {
                let node = self.function(function, None);
                let symbol = function.id.as_ref().and_then(Self::bound);
                if let (Some(symbol), Kind::Function(index)) = (symbol, &self.module.nodes[node].kind) {
                    self.module.symbols[symbol].role = Role::Function(*index);
                }
                return node;
            }
            Declaration::ClassDeclaration(class) => {
                let node = self.class(class);
                let symbol = class.id.as_ref().and_then(Self::bound);
                if let (Some(symbol), Kind::Class(index)) = (symbol, &self.module.nodes[node].kind) {
                    let index = *index;
                    self.module.symbols[symbol].role = Role::Class(index);
                    let name = self.module.symbols[symbol].name.clone();
                    self.module.types.insert(name, Declared::Class(index));
                }
                return node;
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                let read = types::read(&alias.type_annotation);
                self.module
                    .types
                    .insert(alias.id.name.to_string(), Declared::Alias(read));
            }
            Declaration::TSInterfaceDeclaration(written) => {
                let shape = types::shape(&written.body.body);
                let extends = written.extends.iter().map(heritage).collect();
                self.module
                    .types
                    .insert(written.id.name.to_string(), Declared::Interface { shape, extends });
            }
            Declaration::TSEnumDeclaration(written) => {
                self.module.types.insert(written.id.name.to_string(), Declared::Enum);
                if let Some(symbol) = Self::bound(&written.id) {
                    self.module.symbols[symbol].role = Role::Enum;
                    let id = self.add(Kind::Literal(Literal::Other), span);
                    self.source(
                        symbol,
                        Source {
                            from: From::Value(id),
                            path: Vec::new(),
                        },
                    );
                    return id;
                }
            }
            Declaration::TSNamespaceDeclaration(space) => {
                if let TSNamespaceDeclarationBody::TSModuleBlock(block) = &space.body {
                    return self.block(&block.body, block.span);
                }
            }
            _ => {}
        }
        self.nothing(span)
    }
}
