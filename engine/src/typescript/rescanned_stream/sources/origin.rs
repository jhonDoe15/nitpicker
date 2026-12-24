//! Where a stream is from, by what its name was made of or typed as, with imports resolved.
use super::Sources;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, IdentifierReference, ImportDeclarationSpecifier, Statement, TSType,
    TSTypeName,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const MAX_DEPTH: usize = 4;
const LISTENERS: [&str; 4] = ["on", "once", "addListener", "prependListener"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A child process, standard input, a socket or a file.
    Local,
    /// The body of a Node request or response.
    Http,
}

fn plain(module: &str) -> &str {
    module.strip_prefix("node:").unwrap_or(module)
}

fn required<'b>(expression: &'b Expression<'b>) -> Option<&'b str> {
    let Expression::CallExpression(call) = expression.get_inner_expression() else { return None };
    let is_require = matches!(&call.callee, Expression::Identifier(name) if name.name == "require");
    match call.arguments.first() {
        Some(Argument::StringLiteral(literal)) if is_require => literal.value.as_str(),
        _ => None,
    }
}

impl<'b> Sources<'b> {
    /// The module a name was imported or required from, and the name it has there.
    pub(super) fn imported(&self, symbol: SymbolId) -> Option<(&'b str, &'b str)> {
        let name = self.nodes.semantic.scoping().symbol_name(symbol);
        let span = self.nodes.semantic.scoping().symbol_span(symbol);
        if let Some(declarator) = self.nodes.declarator(symbol) {
            let module = plain(required(declarator.init.as_ref()?)?);
            let destructured = matches!(declarator.id, BindingPattern::ObjectPattern(_));
            let name = self.nodes.text(span);
            return Some((module, if destructured { name } else { "*" }));
        }
        let AstKind::Program(program) = self.nodes.semantic.nodes().iter().next()?.kind() else { return None };
        program.body.iter().find_map(|statement| {
            let Statement::ImportDeclaration(import) = statement else { return None };
            let module = plain(import.source.value.as_str()?);
            import.specifiers.iter().flatten().find_map(|specifier| {
                let (local, exported) = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(each) => {
                        (&each.local, self.nodes.text(each.imported.span()))
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(each) => (&each.local, "*"),
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(each) => (&each.local, "*"),
                };
                (local.name == name && local.span == span).then_some((module, exported))
            })
        })
    }

    /// The module and the name of a function that is called: `spawn(..)` or `net.connect(..)`.
    fn called(&self, callee: &'b Expression<'b>) -> Option<(&'b str, &'b str)> {
        match callee.get_inner_expression() {
            Expression::Identifier(name) => self.imported(self.nodes.symbol(name)?),
            Expression::StaticMemberExpression(member) => {
                let module = match member.object.get_inner_expression() {
                    Expression::Identifier(owner) => self.imported(self.nodes.symbol(owner)?)?.0,
                    other => plain(required(other)?),
                };
                Some((module, member.property.name.as_str()))
            }
            _ => None,
        }
    }

    pub fn origin(&self, stream: &'b Expression<'b>) -> Option<Origin> {
        self.origin_within(stream, 0)
    }

    fn origin_within(&self, stream: &'b Expression<'b>, depth: usize) -> Option<Origin> {
        if depth > MAX_DEPTH {
            return None;
        }
        match stream.get_inner_expression() {
            Expression::StaticMemberExpression(member) => self.member_origin(member, depth),
            Expression::Identifier(name) => self.name_origin(name, depth),
            Expression::NewExpression(made) => {
                let (module, name) = self.called(&made.callee)?;
                (module == "net" && name == "Socket").then_some(Origin::Local)
            }
            Expression::CallExpression(call) => match self.called(&call.callee) {
                Some(("net" | "tls", "connect" | "createConnection")) => Some(Origin::Local),
                Some(("fs" | "fs/promises", "createReadStream")) => Some(Origin::Local),
                _ => match call.callee.get_inner_expression() {
                    Expression::StaticMemberExpression(member)
                        if matches!(member.property.name.as_str(), "setEncoding" | "on") =>
                    {
                        self.origin_within(&member.object, depth + 1)
                    }
                    _ => None,
                },
            },
            _ => None,
        }
    }

    fn is_child(&self, value: &'b Expression<'b>) -> bool {
        let Expression::CallExpression(call) = value.get_inner_expression() else { return false };
        match self.called(&call.callee) {
            Some(("child_process", "spawn" | "fork" | "exec" | "execFile")) => true,
            Some((module, "*")) => module.ends_with("cross-spawn"),
            _ => false,
        }
    }

    fn member_origin(&self, member: &'b oxc_ast::ast::StaticMemberExpression<'b>, depth: usize) -> Option<Origin> {
        let property = member.property.name.as_str();
        let object = member.object.get_inner_expression();
        if let Expression::Identifier(owner) = object
            && owner.name == "process"
            && property == "stdin"
            && self
                .nodes
                .symbol(owner)
                .is_none_or(|symbol| self.imported(symbol).is_some_and(|(module, _)| module == "process"))
        {
            return Some(Origin::Local);
        }
        let output = matches!(property, "stdout" | "stderr");
        (output && (self.holds_child(object, depth) || self.declares_stream(object, property))).then_some(Origin::Local)
    }

    fn holds_child(&self, holder: &'b Expression<'b>, depth: usize) -> bool {
        if self.is_child(holder) {
            return true;
        }
        match holder {
            Expression::Identifier(name) => {
                let Some(symbol) = self.nodes.symbol(name) else { return false };
                let made = self.nodes.declarator(symbol).and_then(|declarator| declarator.init.as_ref());
                made.is_some_and(|made| self.is_child(made) || depth < MAX_DEPTH && self.holds_child(made, depth + 1))
                    || self.typed(symbol).is_some_and(|found| found == ("child_process", "ChildProcess"))
                    || self.assigned(&self.named(name)).into_iter().any(|value| self.is_child(value))
            }
            Expression::StaticMemberExpression(member) => {
                self.assigned(&self.member(member)).into_iter().any(|value| self.is_child(value))
            }
            _ => false,
        }
    }

    /// What a place is set to anywhere in the file.
    fn assigned(&self, place: &Option<super::Place>) -> Vec<&'b Expression<'b>> {
        let values = self.index.assignments.iter().copied().filter_map(|assignment| {
            let target = match &assignment.left {
                oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(name) => self.named(name),
                oxc_ast::ast::AssignmentTarget::StaticMemberExpression(member) => self.member(member),
                _ => None,
            };
            (place.is_some() && target == *place).then_some(&assignment.right)
        });
        values.collect()
    }

    /// The imported type a name is declared with.
    fn typed(&self, symbol: SymbolId) -> Option<(&'b str, &'b str)> {
        let nodes = self.nodes.semantic.nodes();
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let written =
            [declared].into_iter().chain(nodes.ancestor_ids(declared)).take(2).find_map(|id| match nodes.kind(id) {
                AstKind::FormalParameter(parameter) => parameter.type_annotation.as_deref(),
                AstKind::VariableDeclarator(declarator) => declarator.type_annotation.as_deref(),
                _ => None,
            })?;
        let TSType::TSTypeReference(reference) = &written.type_annotation else { return None };
        match &reference.type_name {
            TSTypeName::IdentifierReference(name) => self.imported(self.nodes.symbol(name)?),
            _ => None,
        }
    }

    fn name_origin(&self, name: &IdentifierReference, depth: usize) -> Option<Origin> {
        let symbol = self.nodes.symbol(name)?;
        match self.typed(symbol) {
            Some(("net" | "tls", "Socket" | "TLSSocket")) | Some(("fs", "ReadStream")) => return Some(Origin::Local),
            Some(("http" | "https" | "http2", "IncomingMessage")) => return Some(Origin::Http),
            _ => {}
        }
        if let Some(made) = self.nodes.declarator(symbol).and_then(|declarator| declarator.init.as_ref()) {
            return self.origin_within(made, depth + 1);
        }
        self.callback_origin(symbol)
    }

    /// A parameter of the function that `createServer`, `get` or `request` calls back.
    fn callback_origin(&self, symbol: SymbolId) -> Option<Origin> {
        let nodes = self.nodes.semantic.nodes();
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let mut chain = [declared].into_iter().chain(nodes.ancestor_ids(declared));
        let function =
            chain.find(|id| matches!(nodes.kind(*id), AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)))?;
        let AstKind::CallExpression(call) = nodes.parent_kind(function) else { return None };
        match self.called(&call.callee)? {
            ("net" | "tls", "createServer") => Some(Origin::Local),
            ("http" | "https" | "http2", "createServer" | "get" | "request") => Some(Origin::Http),
            _ => None,
        }
    }

    /// The stream whose chunks a function is handed at a position: as a listener, or by a call that passes one on.
    pub fn handed_origin(&self, function: NodeId, position: usize, depth: usize) -> Option<Origin> {
        if let Some(found) = self.index.handed.borrow().get(&(function, position)) {
            return *found;
        }
        self.index.handed.borrow_mut().insert((function, position), None);
        let found = self.look_for_origin(function, position, depth);
        self.index.handed.borrow_mut().insert((function, position), found);
        found
    }

    fn look_for_origin(&self, function: NodeId, position: usize, depth: usize) -> Option<Origin> {
        if depth > MAX_DEPTH {
            return None;
        }
        let nodes = self.nodes.semantic.nodes();
        if let AstKind::CallExpression(call) = nodes.parent_kind(function)
            && let Some(stream) = listened(call)
        {
            return if position == 0 { self.origin(stream) } else { None };
        }
        let name = self.function_name(function)?;
        self.index.calls.iter().copied().find_map(|call| {
            if let Some(stream) = listened(call) {
                let handler = call.arguments.get(1).and_then(Argument::as_expression)?;
                return (names(bound(handler), name) && position == 0).then(|| self.origin(stream)).flatten();
            }
            names(&call.callee, name).then_some(())?;
            let passed = call.arguments.get(position).and_then(Argument::as_expression)?;
            self.chunk_within(passed, depth + 1).and_then(|chunk| chunk.origin)
        })
    }

    fn function_name(&self, function: NodeId) -> Option<&'b str> {
        let nodes = self.nodes.semantic.nodes();
        if let AstKind::Function(function) = nodes.kind(function)
            && let Some(id) = &function.id
        {
            return Some(id.name.as_str());
        }
        match nodes.parent_kind(function) {
            AstKind::VariableDeclarator(declarator) => {
                declarator.id.get_binding_identifier().map(|id| id.name.as_str())
            }
            AstKind::MethodDefinition(method) => Some(self.nodes.text(method.key.span())),
            AstKind::PropertyDefinition(property) => Some(self.nodes.text(property.key.span())),
            _ => None,
        }
    }
}

/// The stream of `stream.on('data', handler)`.
fn listened<'b>(call: &'b oxc_ast::ast::CallExpression<'b>) -> Option<&'b Expression<'b>> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else { return None };
    let data = matches!(call.arguments.first(), Some(Argument::StringLiteral(event)) if event.value == "data");
    (data && LISTENERS.contains(&member.property.name.as_str())).then_some(&member.object)
}

/// The function of `handler.bind(this)`.
fn bound<'b>(handler: &'b Expression<'b>) -> &'b Expression<'b> {
    match handler.get_inner_expression() {
        Expression::CallExpression(call) => match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(member) if member.property.name == "bind" => &member.object,
            _ => handler,
        },
        other => other,
    }
}

/// `name` or `this.name`.
fn names(expression: &Expression, name: &str) -> bool {
    match expression.get_inner_expression() {
        Expression::Identifier(found) => found.name == name,
        Expression::StaticMemberExpression(member) => {
            matches!(member.object, Expression::ThisExpression(_)) && member.property.name == name
        }
        _ => false,
    }
}
