//! Which import a written object comes from: the name itself, a member of it, or a local `const` for either.
use crate::typescript::row_fetches::find::{Module, export_name};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, ImportDeclarationSpecifier, Statement};
use oxc_semantic::SymbolId;

const MAX_ALIASES: usize = 8;

/// One property on the way to the written object; `None` when its name is computed.
pub type Step = Option<String>;

pub struct Origin<'b> {
    /// The module as the import writes it.
    pub source: &'b str,
    /// How the writing file calls the exported value.
    pub name: String,
    pub export: String,
    pub path: Vec<Step>,
}

/// The import that binds `symbol`: its module, and the name exported there, or `None` for the whole namespace.
fn imported<'b>(module: Module<'b, 'b>, symbol: SymbolId) -> Option<(&'b str, &'b str, Option<&'b str>)> {
    module.program.body.iter().find_map(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return None;
        };
        if import.import_kind.is_type() {
            return None;
        }
        let source = import.source.value.as_str()?;
        import.specifiers.iter().flatten().find_map(|specifier| {
            let local = specifier.local();
            let export = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(each) if !each.import_kind.is_type() => {
                    Some(export_name(&each.imported)?)
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default"),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
                ImportDeclarationSpecifier::ImportSpecifier(_) => return None,
            };
            (local.symbol_id.get() == Some(symbol)).then_some((source, local.name.as_str(), export))
        })
    })
}

/// The properties a destructuring pattern takes to reach the name `symbol`.
fn taken(pattern: &BindingPattern, symbol: SymbolId) -> Option<Vec<Step>> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => (id.symbol_id.get() == Some(symbol)).then(Vec::new),
        BindingPattern::ObjectPattern(object) => object.properties.iter().find_map(|property| {
            let mut path = taken(&property.value, symbol)?;
            path.insert(0, Some(property.key.static_name()?.as_str()?.to_string()));
            Some(path)
        }),
        _ => None,
    }
}

fn named<'b>(
    nodes: &Nodes<'b>,
    module: Module<'b, 'b>,
    identifier: &IdentifierReference,
    depth: usize,
) -> Option<Origin<'b>> {
    let symbol = nodes.symbol(identifier)?;
    if let Some((source, local, export)) = imported(module, symbol) {
        let export = export.unwrap_or("*").to_string();
        return Some(Origin {
            source,
            name: local.to_string(),
            export,
            path: Vec::new(),
        });
    }
    let declarator = nodes.declarator(symbol)?;
    if !nodes.semantic.scoping().symbol_flags(symbol).is_const_variable() || depth >= MAX_ALIASES {
        return None;
    }
    let path = taken(&declarator.id, symbol)?;
    let mut origin = reached(nodes, module, declarator.init.as_ref()?, depth + 1)?;
    origin.path.extend(path);
    Some(origin)
}

fn reached<'b>(
    nodes: &Nodes<'b>,
    module: Module<'b, 'b>,
    object: &'b Expression<'b>,
    depth: usize,
) -> Option<Origin<'b>> {
    let object = object.get_inner_expression();
    if let Expression::Identifier(identifier) = object {
        return named(nodes, module, identifier, depth);
    }
    if let Expression::ChainExpression(chain) = object {
        let member = chain.expression.as_member_expression()?;
        let mut origin = reached(nodes, module, member.object(), depth)?;
        origin.path.push(
            member
                .static_property_name()
                .and_then(|name| name.as_str().map(String::from)),
        );
        return Some(origin);
    }
    let member = object.as_member_expression()?;
    let mut origin = reached(nodes, module, member.object(), depth)?;
    origin.path.push(
        member
            .static_property_name()
            .and_then(|name| name.as_str().map(String::from)),
    );
    Some(origin)
}

pub fn of<'b>(nodes: &Nodes<'b>, module: Module<'b, 'b>, object: &'b Expression<'b>) -> Option<Origin<'b>> {
    let mut origin = reached(nodes, module, object, 0)?;
    if origin.export == "*" {
        if origin.path.is_empty() {
            return None;
        }
        let export = origin.path.remove(0)?;
        origin.name = format!("{}.{export}", origin.name);
        origin.export = export;
    }
    Some(origin)
}
