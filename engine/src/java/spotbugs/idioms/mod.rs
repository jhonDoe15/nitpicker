//! Whole SpotBugs detectors that look at the code of each method on its own: IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD
//! (ConfusionBetweenInheritedAndOuterMethod), IT_NO_SUCH_ELEMENT (IteratorIdioms), DM_DEFAULT_ENCODING
//! (DefaultEncodingDetector) and UCF_USELESS_CONTROL_FLOW with UCF_USELESS_CONTROL_FLOW_NEXT_LINE (FindUselessControlFlow),
//! and SBSC_USE_STRINGBUFFER_CONCATENATION (StringConcatenation).
mod concat;
mod control;
pub mod encoding;
mod encoding_ascii;
mod iterators;
mod outer;
pub(super) mod outer_this;

use super::statements::{member_label, own_nodes};
use super::{Context, names, place};
use crate::java::helpers::{class_body, has_modifier};
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

/// One method of the class file: a declared method or constructor, the static initializer, or the body of a lambda.
pub struct Compiled<'a> {
    pub label: String,
    /// The declaration, the class for the constructor javac writes, or the lambda.
    pub member: Node<'a>,
    /// The nodes of its code in source order, without classes declared inside and lambdas.
    pub nodes: Vec<Node<'a>>,
    pub lambda: bool,
}

pub(super) fn initializes(member: Node, interface: bool, wanted_static: bool) -> bool {
    match member.kind() {
        "field_declaration" => (has_modifier(member, "static") || interface) == wanted_static,
        "constant_declaration" | "enum_constant" => wanted_static,
        "static_initializer" => wanted_static,
        "block" => !wanted_static,
        _ => false,
    }
}

pub(super) fn delegates(constructor: Node) -> bool {
    super::classes::lines::delegates(constructor)
}

/// The methods javac writes for a class, with the code each one holds. Field initializers and initializer blocks
/// go into every constructor that does not start with `this(...)`, or the one javac writes when none is declared.
pub fn compiled<'a>(context: &Context<'a>, own: &str, class: Node<'a>) -> Vec<Compiled<'a>> {
    let Some(body) = class_body(class) else {
        return Vec::new();
    };
    let interface = matches!(class.kind(), "interface_declaration" | "annotation_type_declaration");
    let members = place::members(body);
    let initializers = |fixed: bool| -> Vec<Node<'a>> {
        members
            .iter()
            .copied()
            .filter(|member| initializes(*member, interface, fixed))
            .collect()
    };
    let instance = initializers(false);
    let mut gathered = Gathered::default();
    let with_code = members
        .iter()
        .filter(|member| is_constructor(member) || member.kind() == "method_declaration");
    for member in with_code {
        let runs_initializers = is_constructor(member) && !delegates(*member);
        let initialized: &[Node] = if runs_initializers { &instance } else { &[] };
        let parts = [initialized, &[*member]].concat();
        gathered.add(member_label(context, own, class, *member), *member, &parts);
    }
    let constructs = members.iter().any(is_constructor);
    if !constructs && !interface && !instance.is_empty() {
        let label = if matches!(class.kind(), "object_creation_expression" | "enum_constant") {
            Some(names::anonymous(context, own, class))
        } else {
            member_label(context, own, class, class)
        };
        gathered.add(label, class, &instance);
    }
    let statics = initializers(true);
    if !statics.is_empty() {
        let binary = names::binary(context, own);
        let simple = binary.rsplit(['.', '$']).next().unwrap_or(&binary);
        let label = format!("{binary}.<static initializer for {simple}>()");
        gathered.add(Some(label), class, &statics);
    }
    gathered.add_lambdas(context);
    gathered.methods
}

fn is_constructor(member: &Node) -> bool {
    member.kind().ends_with("constructor_declaration")
}

#[derive(Default)]
struct Gathered<'a> {
    methods: Vec<Compiled<'a>>,
    /// The lambdas met so far, whose code goes into methods of its own.
    lambdas: Vec<Node<'a>>,
}

impl<'a> Gathered<'a> {
    /// Adds the method made of these parts, when it has a label.
    fn add(&mut self, label: Option<String>, member: Node<'a>, parts: &[Node<'a>]) {
        let mut nodes = Vec::new();
        for part in parts {
            own_nodes(*part, &mut nodes, &mut self.lambdas);
        }
        if let Some(label) = label {
            self.methods.push(Compiled {
                label,
                member,
                nodes,
                lambda: false,
            });
        }
    }

    fn add_lambdas(&mut self, context: &Context) {
        while let Some(lambda) = self.lambdas.pop() {
            let mut nodes = Vec::new();
            own_nodes(lambda, &mut nodes, &mut self.lambdas);
            if let Some(label) = names::lambda(context, lambda) {
                self.methods.push(Compiled {
                    label,
                    member: lambda,
                    nodes,
                    lambda: true,
                });
            }
        }
    }
}

/// A method as SpotBugs prints one it calls: the class without the package when it is `java.lang`, then the
/// simple names of the erased parameters.
pub fn called(context: &Context, class: &str, name: &str, parameters: &[crate::java::types::model::Type]) -> String {
    let binary = names::binary(context, class);
    let shown = binary
        .strip_prefix("java.lang.")
        .filter(|rest| !rest.contains('.'))
        .unwrap_or(&binary);
    let listed: Vec<String> = parameters.iter().map(|kind| names::simple(context, kind)).collect();
    if name == "<init>" {
        return format!("new {shown}({})", listed.join(", "));
    }
    format!("{shown}.{name}({})", listed.join(", "))
}

pub use control::writes_nothing;

pub fn idioms<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(&[
        outer::PATTERN,
        iterators::PATTERN,
        encoding::PATTERN,
        concat::PATTERN,
        control::USELESS,
        control::NEXT_LINE,
    ]) {
        return;
    }
    if !(TYPE_DECLARATIONS.contains(&class.kind()) || class_body(class).is_some()) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
        return;
    };
    let methods = compiled(context, &own, class);
    outer::check(context, &own, class, &methods);
    iterators::check(context, &own, class, &methods);
    encoding::check(context, &own, &methods);
    control::check(context, &methods);
    concat::check(context, &methods);
}
