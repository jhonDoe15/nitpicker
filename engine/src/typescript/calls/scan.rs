use super::sites::Site;
use crate::context::calls::{Call, Function, Parameter, ReturnType};
use crate::typescript::ParsedFile;
use crate::typescript::context::module::{self, Export};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, TSType, TSTypeAnnotation};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use std::collections::HashMap;

pub enum Found {
    Call(Box<Call>, bool),
    Value(&'static str),
}

pub struct Import {
    pub source: String,
    pub imported: Option<String>,
    pub uses: Vec<(Option<String>, Found)>,
    pub built: Vec<(String, Call)>,
}

pub struct Scanned {
    pub file: String,
    pub script: bool,
    pub functions: Vec<Function>,
    pub top: HashMap<String, usize>,
    pub constants: HashMap<String, String>,
    pub enums: Vec<String>,
    pub exports: Vec<Export>,
    pub imports: Vec<Import>,
    pub loaded: Vec<String>,
}

fn return_type(site: &Site, annotation: Option<&TSTypeAnnotation>) -> Option<ReturnType> {
    let written = &annotation?.type_annotation;
    let span = written.span();
    let (mut named, mut shared) = (false, false);
    if let TSType::TSTypeReference(reference) = written {
        named = true;
        let name = site.file.slice(reference.type_name.span().start, reference.type_name.span().end);
        let scoping = site.semantic.scoping();
        shared = scoping.get_root_binding(name.into()).is_none_or(|symbol| {
            let declared = scoping.symbol_declaration(symbol);
            let parent = site.kind(site.semantic.nodes().parent_id(declared));
            let exported = matches!(parent, AstKind::ExportDeclaration(_));
            exported || site.semantic.symbol_references(symbol).count() > 1
        });
    }
    Some(ReturnType { text: site.file.slice(span.start, span.end).to_string(), named, shared })
}

fn parameters(site: &Site, params: &FormalParameters) -> Vec<Parameter> {
    let text = |span: oxc_span::Span| site.file.slice(span.start, span.end).to_string();
    let mut listed: Vec<Parameter> = params
        .items
        .iter()
        .map(|item| Parameter {
            name: text(item.pattern.span()),
            optional: item.optional || item.initializer.is_some(),
            rest: false,
        })
        .collect();
    if let Some(rest) = &params.rest {
        listed.push(Parameter { name: text(rest.rest.argument.span()), optional: true, rest: true });
    }
    listed
}

struct Declared<'s> {
    name: String,
    symbol: Option<SymbolId>,
    node: NodeId,
    params: Vec<Parameter>,
    annotation: Option<&'s TSTypeAnnotation<'s>>,
}

fn declared<'a>(site: &Site<'_, 'a>, node: NodeId) -> Option<Declared<'a>> {
    match site.kind(node) {
        AstKind::Function(function) if function.body.is_some() => {
            let parent = site.kind(site.semantic.nodes().parent_id(node));
            let anonymous = matches!(parent, AstKind::ExportDefaultDeclaration(_));
            if !anonymous && !function.is_declaration() {
                return None;
            }
            let id = function.id.as_ref();
            Some(Declared {
                name: id.map_or_else(|| "default".to_string(), |id| id.name.to_string()),
                symbol: id.and_then(|id| id.symbol_id.get()),
                node,
                params: parameters(site, &function.params),
                annotation: function.return_type.as_deref(),
            })
        }
        AstKind::VariableDeclarator(declarator) => {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else { return None };
            let (params, annotation) = match declarator.init.as_ref()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(it) => (&it.params, it.return_type.as_deref()),
                Expression::FunctionExpression(it) => (&it.params, it.return_type.as_deref()),
                _ => return None,
            };
            let params = parameters(site, params);
            let name = id.name.to_string();
            Some(Declared { name, symbol: id.symbol_id.get(), node, params, annotation })
        }
        _ => None,
    }
}

fn used(site: &Site, node: NodeId) -> Option<Found> {
    let (child, parent) = site.up(node);
    let span = site.kind(child).span();
    match site.kind(parent) {
        AstKind::CallExpression(call) if call.callee.span() == span => {
            Some(Found::Call(Box::new(site.call(parent, call)), false))
        }
        AstKind::ExportSpecifier(_) | AstKind::ExportNamedDeclaration(_) => None,
        AstKind::ExportDefaultDeclaration(_) => None,
        _ => Some(Found::Value("used as a value")),
    }
}

fn function(site: &Site, found: Declared) -> Function {
    let mut function = Function {
        file: site.relative.to_string(),
        line: site.line(site.kind(found.node).span()),
        name: found.name,
        exported: false,
        params: found.params,
        return_type: return_type(site, found.annotation),
        incomplete: None,
        calls: Vec::new(),
    };
    let Some(symbol) = found.symbol else { return function };
    if !site.semantic.scoping().symbol_redeclarations(symbol).is_empty() {
        function.incomplete = Some("declared more than once".to_string());
    }
    for reference in site.semantic.symbol_references(symbol) {
        let reason = if reference.is_write() {
            "reassigned"
        } else if !reference.is_value() {
            "used as a type"
        } else {
            match used(site, reference.node_id()) {
                Some(Found::Call(call, _)) => {
                    function.calls.push(*call);
                    continue;
                }
                Some(Found::Value(reason)) => reason,
                None => continue,
            }
        };
        function.incomplete = Some(reason.to_string());
    }
    function
}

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

fn imported(site: &Site, source: &str, imported: Option<String>, symbol: SymbolId) -> Import {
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

fn loaded(site: &Site, node: NodeId) -> Option<String> {
    let source = match site.kind(node) {
        AstKind::TSImportType(import) => return import.source.value.as_str().map(str::to_string),
        AstKind::ImportExpression(import) => &import.source,
        AstKind::CallExpression(call) => {
            if !matches!(&call.callee, Expression::Identifier(id) if id.name == "require") {
                return None;
            }
            call.arguments.first()?.as_expression()?
        }
        _ => return None,
    };
    let Expression::StringLiteral(source) = source.get_inner_expression() else { return None };
    source.value.as_str().map(str::to_string)
}

pub fn file(file: &ParsedFile, relative: &str, test: bool) -> Scanned {
    let semantic = oxc_semantic::SemanticBuilder::new().with_build_nodes(true).build(file.program).semantic;
    let site = Site { file, semantic: &semantic, relative, test };
    let exports = module::of(file, relative).exports;
    let scoping = semantic.scoping();
    let mut scanned = Scanned {
        file: relative.to_string(),
        script: exports.is_empty(),
        functions: Vec::new(),
        top: HashMap::new(),
        constants: HashMap::new(),
        enums: Vec::new(),
        exports,
        imports: Vec::new(),
        loaded: Vec::new(),
    };
    for node in semantic.nodes().iter() {
        let id = node.id();
        scanned.loaded.extend(loaded(&site, id));
        match node.kind() {
            AstKind::TSEnumDeclaration(listed) => {
                let name = listed.id.name.to_string();
                if matches!(site.kind(semantic.nodes().parent_id(id)), AstKind::ExportDeclaration(_)) {
                    scanned.script = false;
                    scanned.exports.push(Export::Local { exported: name.clone(), local: name.clone() });
                }
                scanned.enums.push(name);
            }
            AstKind::VariableDeclarator(declarator) => {
                let parent = site.kind(semantic.nodes().parent_id(id));
                let fixed = matches!(parent, AstKind::VariableDeclaration(it) if it.kind.is_const());
                if let (true, BindingPattern::BindingIdentifier(name), Some(value)) =
                    (fixed, &declarator.id, &declarator.init)
                    && let Some(value) = site.constant(value)
                {
                    scanned.constants.insert(name.name.to_string(), value);
                }
            }
            AstKind::ImportDeclaration(import) => {
                scanned.script = false;
                for specifier in import.specifiers.iter().flatten() {
                    use oxc_ast::ast::ImportDeclarationSpecifier as Specifier;
                    let name = match specifier {
                        Specifier::ImportSpecifier(named) => Some(named.imported.name().to_string()),
                        Specifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                        Specifier::ImportNamespaceSpecifier(_) => None,
                    };
                    let Some(symbol) = specifier.local().symbol_id.get() else { continue };
                    let Some(source) = import.source.value.as_str() else { continue };
                    scanned.imports.push(imported(&site, source, name, symbol));
                }
            }
            _ => {}
        }
        let Some(found) = declared(&site, id) else { continue };
        let top = found.symbol.is_none_or(|symbol| scoping.symbol_scope_id(symbol) == scoping.root_scope_id());
        if top {
            scanned.top.insert(found.name.clone(), scanned.functions.len());
        }
        scanned.functions.push(function(&site, found));
    }
    scanned
}
