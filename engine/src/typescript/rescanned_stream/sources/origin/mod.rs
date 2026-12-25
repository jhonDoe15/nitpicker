//! Where a stream is from, by what its name was made of or typed as, with imports resolved.
mod declared;
mod typed;

use super::Sources;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, IdentifierReference, ImportDeclarationSpecifier, Statement,
    StaticMemberExpression,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use typed::of_type;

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
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return None;
    };
    let is_require = matches!(&call.callee, Expression::Identifier(name) if name.name == "require");
    match call.arguments.first() {
        Some(Argument::StringLiteral(literal)) if is_require => literal.value.as_str(),
        _ => None,
    }
}

impl<'b> Sources<'b> {
    /// The module a name was imported or required from, and the name it has there.
    pub(in super::super) fn imported(&self, symbol: SymbolId) -> Option<(&'b str, &'b str)> {
        let name = self.nodes.semantic.scoping().symbol_name(symbol);
        let span = self.nodes.semantic.scoping().symbol_span(symbol);
        if let Some(declarator) = self.nodes.declarator(symbol) {
            let module = plain(required(declarator.init.as_ref()?)?);
            let destructured = matches!(declarator.id, BindingPattern::ObjectPattern(_));
            let name = self.nodes.text(span);
            return Some((module, if destructured { name } else { "*" }));
        }
        let AstKind::Program(program) = self.nodes.semantic.nodes().iter().next()?.kind() else {
            return None;
        };
        program.body.iter().find_map(|statement| {
            let Statement::ImportDeclaration(import) = statement else {
                return None;
            };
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
    pub(super) fn called(&self, callee: &'b Expression<'b>) -> Option<(&'b str, &'b str)> {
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
            Expression::StaticMemberExpression(member) => self.member_origin(stream, member, depth),
            Expression::Identifier(name) => self.name_origin(name, depth),
            Expression::PrivateFieldExpression(_) => self.held_origin(stream, depth),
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
        let Expression::CallExpression(call) = value.get_inner_expression() else {
            return false;
        };
        match self.called(&call.callee) {
            Some(("child_process", "spawn" | "fork" | "exec" | "execFile")) => true,
            Some((module, "*")) => module.ends_with("cross-spawn"),
            _ => false,
        }
    }

    fn member_origin(
        &self,
        whole: &'b Expression<'b>,
        member: &'b StaticMemberExpression<'b>,
        depth: usize,
    ) -> Option<Origin> {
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
        if matches!(object, Expression::ThisExpression(_)) {
            return self.held_origin(whole, depth);
        }
        let output = matches!(property, "stdout" | "stderr");
        (output && (self.holds_child(object, depth) || self.declares_stream(object, property))).then_some(Origin::Local)
    }

    /// A stream that a member of the class holds, by its type or by what it is set to.
    fn held_origin(&self, held: &'b Expression<'b>, depth: usize) -> Option<Origin> {
        let typed = self.typed(held).and_then(of_type);
        typed.or_else(|| {
            self.values(held)
                .into_iter()
                .find_map(|value| self.origin_within(value, depth + 1))
        })
    }

    fn holds_child(&self, holder: &'b Expression<'b>, depth: usize) -> bool {
        if self.is_child(holder) {
            return true;
        }
        if depth > MAX_DEPTH {
            return false;
        }
        self.typed(holder)
            .is_some_and(|found| found == ("child_process", "ChildProcess"))
            || self
                .values(holder)
                .into_iter()
                .any(|value| self.holds_child(value, depth + 1))
    }

    fn name_origin(&self, name: &IdentifierReference, depth: usize) -> Option<Origin> {
        let symbol = self.nodes.symbol(name)?;
        if let Some(found) = self.symbol_type(symbol).and_then(of_type) {
            return Some(found);
        }
        if let Some(made) = self
            .nodes
            .declarator(symbol)
            .and_then(|declarator| declarator.init.as_ref())
        {
            return self.origin_within(made, depth + 1);
        }
        self.callback_origin(symbol)
    }
    /// A parameter of the function that `createServer`, `get` or `request` calls back.
    fn callback_origin(&self, symbol: SymbolId) -> Option<Origin> {
        let nodes = self.nodes.semantic.nodes();
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let mut chain = [declared].into_iter().chain(nodes.ancestor_ids(declared));
        let function = chain.find(|id| {
            matches!(
                nodes.kind(*id),
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
            )
        })?;
        let AstKind::CallExpression(call) = nodes.parent_kind(function) else {
            return None;
        };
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
        if let Some(listeners) = self.index.listeners.get(&function) {
            return listeners
                .iter()
                .find_map(|listener| (position == 0).then(|| self.origin(listener.stream))?);
        }
        if let AstKind::CallExpression(call) = self.nodes.semantic.nodes().parent_kind(function)
            && let Some(stream) = listened(call)
        {
            return if position == 0 { self.origin(stream) } else { None };
        }
        self.index.calls_to.get(&function)?.iter().find_map(|call| {
            let passed = call.arguments.get(position).and_then(Argument::as_expression)?;
            self.chunk_within(passed, depth + 1).and_then(|chunk| chunk.origin)
        })
    }
}

/// The stream of `stream.on('data', handler)`.
fn listened<'b>(call: &'b oxc_ast::ast::CallExpression<'b>) -> Option<&'b Expression<'b>> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let data = matches!(call.arguments.first(), Some(Argument::StringLiteral(event)) if event.value == "data");
    (data && LISTENERS.contains(&member.property.name.as_str())).then_some(&member.object)
}
