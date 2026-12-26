//! `auth/HandlerAuth.java`: `HandlerWithoutAuth`, a request handler of a controller with no security annotation,
//! where nearly all handlers of the module declare one.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::report::Report;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const RULE: &str = "HandlerWithoutAuth";
const MIN_HANDLERS: usize = 10;
const SHARE: usize = 90;
const CONTROLLERS: &[&str] = &[
    "Lorg/springframework/web/bind/annotation/RestController;",
    "Lorg/springframework/stereotype/Controller;",
];
const MAPPINGS: &[&str] = &[
    "Lorg/springframework/web/bind/annotation/RequestMapping;",
    "Lorg/springframework/web/bind/annotation/GetMapping;",
    "Lorg/springframework/web/bind/annotation/PostMapping;",
    "Lorg/springframework/web/bind/annotation/PutMapping;",
    "Lorg/springframework/web/bind/annotation/DeleteMapping;",
    "Lorg/springframework/web/bind/annotation/PatchMapping;",
];
const SECURITY: &[&str] = &[
    "Lorg/springframework/security/access/prepost/PreAuthorize;",
    "Lorg/springframework/security/access/prepost/PostAuthorize;",
    "Lorg/springframework/security/access/annotation/Secured;",
    "Ljakarta/annotation/security/RolesAllowed;",
    "Ljavax/annotation/security/RolesAllowed;",
    "Ljakarta/annotation/security/PermitAll;",
    "Ljavax/annotation/security/PermitAll;",
    "Ljakarta/annotation/security/DenyAll;",
];
const PUBLIC_MARKS: &[&str] = &[
    "Public",
    "Anonymous",
    "AllowAnonymous",
    "Unauthenticated",
    "NoAuth",
    "NoAuthentication",
    "PermitAll",
];

/// The type of an annotation descriptor (`Lp/Name;` gives `p/Name`).
fn type_of(desc: &str) -> &str {
    desc.get(1..desc.len().saturating_sub(1)).unwrap_or("")
}

/// `HandlerAuth.simple`: the simple name of an annotation descriptor.
fn simple(desc: &str) -> &str {
    let from = desc.rfind('/').map_or(0, |slash| slash + 1);
    desc.get(from..desc.len().saturating_sub(1)).unwrap_or("")
}

fn handler(program: &Program, method: &Method) -> bool {
    if method.code.as_ref().is_none_or(|code| code.nodes.is_empty()) {
        return false;
    }
    if method.any_annotation(MAPPINGS).is_some() {
        return true;
    }
    let meta = |annotation: &Annotation| {
        let header = program.index.header(type_of(&annotation.desc));
        MAPPINGS.iter().any(|mapping| header.annotated(mapping))
    };
    method.annotations().any(meta)
}

fn declares(program: &Program, desc: &str) -> Option<String> {
    if SECURITY.contains(&desc) {
        return Some(simple(desc).to_string());
    }
    let name = simple(desc);
    if PUBLIC_MARKS.contains(&name) {
        return Some(name.to_string());
    }
    let header = program.index.header(type_of(desc));
    SECURITY
        .iter()
        .any(|security| header.annotated(security))
        .then(|| name.to_string())
}

fn shape(program: &Program, node: &ClassFile, method: &Method) -> Option<String> {
    let mut found: Vec<&Annotation> = method.annotations().chain(node.annotations()).collect();
    let ancestors = program.index.ancestors(&node.name);
    let parents: Vec<_> = ancestors
        .order
        .iter()
        .filter_map(|ancestor| program.index.node(ancestor))
        .collect();
    for parent in &parents {
        found.extend(parent.class.annotations());
        let inherited = parent
            .class
            .methods
            .iter()
            .filter(|it| it.name == method.name && it.desc == method.desc);
        inherited.for_each(|it| found.extend(it.annotations()));
    }
    found.iter().find_map(|annotation| declares(program, &annotation.desc))
}

pub fn run(program: &Program, report: &mut Report) {
    let mut bare: Vec<Rc<MethodFlow>> = Vec::new();
    let mut shapes: BTreeMap<Vec<u16>, (String, usize)> = BTreeMap::new();
    let mut handlers = 0;
    for node in program.index.project_classes() {
        let class = &node.class;
        if program.index.is_external(&class.name) || class.any_annotation(CONTROLLERS).is_none() {
            continue;
        }
        for (at, method) in class.methods.iter().enumerate() {
            if !handler(program, method) {
                continue;
            }
            handlers += 1;
            match shape(program, class, method) {
                Some(found) => shapes.entry(found.encode_utf16().collect()).or_insert((found, 0)).1 += 1,
                None => bare.push(program.flow(node, at)),
            }
        }
    }
    let declared = handlers - bare.len();
    if handlers < MIN_HANDLERS || declared * 100 < handlers * SHARE {
        return;
    }
    let mut usual: Option<&(String, usize)> = None;
    for entry in shapes.values() {
        if usual.is_none_or(|best| entry.1 > best.1) {
            usual = Some(entry);
        }
    }
    let usual = usual.map_or("", |(name, _)| name.as_str());
    for flow in &bare {
        let mut first = 0;
        while first + 1 < flow.len() && flow.line(first) <= 0 {
            first += 1;
        }
        let extra = vec![
            ("shape", format!("@{usual}").into()),
            ("declared", declared.into()),
            ("total", handlers.into()),
        ];
        report.add(RULE, flow, first, flow.name().to_string(), extra);
    }
}
