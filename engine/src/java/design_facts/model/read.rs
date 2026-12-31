//! A file's imports and a type declaration's members, as `Unit` and `TypeInfo` read them.
use super::{Field, Lombok, Method, Param, TypeInfo, Unit};
use crate::engine::source::{SourceFile, children, named_children};
use crate::java::design_facts::ast::{Ast, Flavor, Id, Kind, STATIC, text};
use crate::java::structure::compact;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

pub(crate) fn read_unit(file: &SourceFile, relative: &str) -> Unit {
    let mut unit = Unit {
        file: relative.to_string(),
        ..Unit::default()
    };
    for node in named_children(file.tree.root_node()) {
        let parts = children(node);
        let name = parts
            .iter()
            .find(|part| matches!(part.kind(), "identifier" | "scoped_identifier"));
        let Some(base) = name.map(|name| compact(file, *name)) else {
            continue;
        };
        match node.kind() {
            "package_declaration" => unit.pkg = base,
            "import_declaration" => {
                let wildcard = parts.iter().any(|part| part.kind() == "asterisk");
                unit.lombok |= base.starts_with("lombok.") || (wildcard && base == "lombok");
                if parts.iter().any(|part| part.kind() == "static") {
                    if wildcard {
                        &mut unit.static_on_demand
                    } else {
                        &mut unit.static_single
                    }
                    .push(base);
                } else if wildcard {
                    unit.on_demand.push(base);
                } else {
                    let simple = base.rsplit('.').next().unwrap_or("").to_string();
                    unit.single.insert(simple, base);
                }
            }
            _ => {}
        }
    }
    unit
}

pub(crate) fn read_type(
    ast: &Ast,
    unit: &Unit,
    at: usize,
    tree: Id,
    outer: Option<&TypeInfo>,
    index: usize,
) -> TypeInfo {
    let class = ast.class(tree);
    let simple = class.name.clone();
    let (qualified, fqn) = match outer {
        None if unit.pkg.is_empty() => (simple.clone(), simple.clone()),
        None => (simple.clone(), format!("{}.{simple}", unit.pkg)),
        Some(outer) => (
            format!("{}.{simple}", outer.qualified),
            format!("{}.{simple}", outer.fqn),
        ),
    };
    let mut info = TypeInfo {
        unit: at,
        tree,
        flavor: class.flavor,
        outer: outer.map(|_| index),
        id: format!("{}#{qualified}", unit.file),
        simple,
        qualified,
        fqn,
        type_vars: class.type_params.iter().cloned().collect(),
        nested: HashMap::new(),
        fields: Vec::new(),
        cases: Vec::new(),
        methods: Vec::new(),
        lombok: Lombok::default(),
        design_kind: "",
        linked: Cell::new(false),
        supers: RefCell::new(Vec::new()),
        superclass: Cell::new(None),
        leaves_sources: Cell::new(false),
    };
    let mut components = Vec::new();
    for member in &class.members {
        if matches!(ast.kind(*member), Kind::Variable(_)) {
            read_field(ast, &mut info, *member, &mut components);
        }
    }
    for member in &class.members {
        if matches!(ast.kind(*member), Kind::Method(_)) {
            let method = read_method(ast, &info, *member, &components);
            info.methods.push(method);
        }
    }
    info
}

fn read_field(ast: &Ast, info: &mut TypeInfo, node: Id, components: &mut Vec<Param>) {
    let variable = ast.variable(node);
    let constant = info.flavor == Flavor::Enum
        && variable
            .init
            .is_some_and(|init| matches!(ast.kind(init), Kind::NewClass { .. }))
        && variable.ty.is_some_and(|ty| {
            text::source_text(ast, ty) == info.simple
                || matches!(ast.kind(ty), Kind::Identifier(name) if *name == info.simple)
        });
    if constant {
        info.cases.push(variable.name.clone());
        return;
    }
    let is_static = variable.mods.has(STATIC) || info.is_interface();
    info.fields.push(Field {
        name: variable.name.clone(),
        node,
        is_static,
    });
    if info.flavor == Flavor::Record && !is_static {
        components.push(Param {
            name: variable.name.clone(),
            ty: variable.ty,
            varargs: false,
        });
    }
}

fn read_method(ast: &Ast, info: &TypeInfo, tree: Id, components: &[Param]) -> Method {
    let written = ast.method(tree);
    let mut params: Vec<Param> = written
        .params
        .iter()
        .map(|param| {
            let variable = ast.variable(*param);
            Param {
                name: variable.name.clone(),
                ty: variable.ty,
                varargs: variable.varargs,
            }
        })
        .collect();
    let bare = written.name == "<init>" && params.is_empty() && !components.is_empty();
    if info.flavor == Flavor::Record && bare && !delegates(ast, written.body) {
        params = components.to_vec();
    }
    Method {
        tree: Some(tree),
        name: written.name.clone(),
        params,
        returns: written.returns,
        flags: written.mods.flags,
        line: ast.at(tree).line,
        type_vars: written.type_params.iter().cloned().collect::<HashSet<_>>(),
        id: String::new(),
        accessor_field: None,
    }
}

/// Whether a constructor calls `this(...)`, which Java 25 lets statements precede.
fn delegates(ast: &Ast, body: Option<Id>) -> bool {
    let Some(Kind::Block(statements)) = body.map(|body| ast.kind(body)) else {
        return false;
    };
    statements
        .iter()
        .any(|statement| text::source_text(ast, *statement).starts_with("this("))
}
