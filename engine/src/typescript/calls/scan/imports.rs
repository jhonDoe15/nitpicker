use super::declarations::used;
use super::{Found, Import};
use crate::context::calls::Call;
use crate::typescript::calls::sites::Site;
use oxc_ast::AstKind;
use oxc_ast::ast::{BinaryOperator, BindingPattern, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const ANY: &str = "*";

fn built(site: &Site, node: NodeId, into: &mut Vec<(String, Call)>) {
    let (_, parent) = site.up(node);
    let AstKind::VariableDeclarator(declarator) = site.kind(parent) else { return };
    let BindingPattern::BindingIdentifier(id) = &declarator.id else { return };
    let Some(symbol) = id.symbol_id.get() else { return };
    for reference in site.semantic.symbol_references(symbol) {
        let (child, parent) = site.up(reference.node_id());
        let AstKind::StaticMemberExpression(member) = site.kind(parent) else { continue };
        if member.object.span() != site.kind(child).span() {
            continue;
        }
        let (child, above) = site.up(parent);
        if let AstKind::CallExpression(call) = site.kind(above)
            && call.callee.span() == site.kind(child).span()
        {
            into.push((member.property.name.to_string(), site.call(above, call)));
        }
    }
}

pub(super) fn imported(site: &Site, source: &str, imported: Option<String>, symbol: SymbolId) -> Import {
    let mut import = Import { source: source.to_string(), imported, uses: Vec::new(), built: Vec::new() };
    for reference in site.semantic.symbol_references(symbol) {
        if !reference.is_value() {
            import.uses.push((None, Found::Value("used as a type")));
            continue;
        }
        let (child, parent) = site.up(reference.node_id());
        let span = site.kind(child).span();
        match site.kind(parent) {
            AstKind::StaticMemberExpression(member) if member.object.span() == span => {
                let name = Some(member.property.name.to_string());
                let found = used(site, parent).unwrap_or(Found::Value("used as a value"));
                if let Found::Call(..) = found {
                    built(site, site.up(parent).1, &mut import.built);
                }
                import.uses.push((name, found));
            }
            AstKind::NewExpression(call) if call.callee.span() == span => {
                let constructed = Call {
                    file: site.relative.to_string(),
                    line: site.line(call.span),
                    caller: site.caller(parent),
                    test: site.test,
                    args: Vec::new(),
                    uses: Vec::new(),
                    catch: None,
                    awaited: false,
                    apart: false,
                };
                built(site, parent, &mut import.built);
                import.uses.push((None, Found::Call(Box::new(constructed), true)));
            }
            _ => {
                if let Some(found) = used(site, reference.node_id()) {
                    if let Found::Call(..) = found {
                        built(site, parent, &mut import.built);
                    }
                    import.uses.push((None, found));
                }
            }
        }
    }
    import
}

fn written(site: &Site, value: &Expression) -> Option<String> {
    match value.get_inner_expression() {
        Expression::StringLiteral(source) => source.value.as_str().map(str::to_string),
        Expression::TemplateLiteral(text) if text.expressions.is_empty() => {
            Some(site.file.slice(text.span.start + 1, text.span.end - 1).to_string())
        }
        other => Some(pattern(other)).filter(|found| !found.starts_with(ANY)),
    }
}

/// The path an expression builds, with `*` for the parts only known at run time.
fn pattern(value: &Expression) -> String {
    match value.get_inner_expression() {
        Expression::StringLiteral(text) => text.value.as_str().unwrap_or(ANY).to_string(),
        Expression::TemplateLiteral(text) => {
            let parts: Vec<&str> = text.quasis.iter().map(|part| part.value.raw.as_str()).collect();
            parts.join(ANY)
        }
        Expression::BinaryExpression(joined) if joined.operator == BinaryOperator::Addition => {
            pattern(&joined.left) + &pattern(&joined.right)
        }
        _ => ANY.to_string(),
    }
}

fn loads(callee: &Expression) -> bool {
    match callee {
        Expression::Identifier(id) => id.name == "require",
        Expression::StaticMemberExpression(member) => {
            let name = member.property.name.as_str();
            let meta = matches!(member.object, Expression::ImportMeta(_)) && name.starts_with("glob");
            meta || name == "requireActual" || name == "importActual"
        }
        _ => false,
    }
}

pub(super) fn loaded(site: &Site, node: NodeId) -> Option<String> {
    match site.kind(node) {
        AstKind::TSImportType(import) => import.source.value.as_str().map(str::to_string),
        AstKind::TSExternalModuleReference(import) => import.expression.value.as_str().map(str::to_string),
        AstKind::ImportExpression(import) => written(site, &import.source),
        AstKind::CallExpression(call) if loads(&call.callee) => {
            written(site, call.arguments.first()?.as_expression()?)
        }
        _ => None,
    }
}
