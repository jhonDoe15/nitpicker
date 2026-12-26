//! HSM_HIDING_METHOD: a static method with the name and erased descriptor of a static method that a superclass
//! makes visible, one finding for each superclass that declares one. SpotBugs gives up on the rest of the class at
//! a native method that hides one.
use super::super::classes::lines;
use super::super::{Context, lombok, names, place};
use crate::engine::source::children;
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::classfile::descriptor_method;
use crate::java::types::compiled::{ACC_PRIVATE, ACC_STATIC, CompiledMethod};
use crate::java::types::model::{Method, Type};
use crate::java::types::scope::TYPE_DECLARATIONS;
use std::collections::HashMap;
use tree_sitter::Node;

const PATTERN: &str = "HSM_HIDING_METHOD";

/// The name SpotBugs prints for a class: its binary name without package and outer classes.
fn simple_name(binary: &str) -> &str {
    let short = names::short(binary);
    short
        .rsplit_once('$')
        .filter(|(outer, _)| !outer.is_empty())
        .map_or(short, |(_, inner)| inner)
}

fn is_main(name: &str, parameters: &[Type]) -> bool {
    name == "main" && matches!(parameters, [Type::Array(element)] if element.erased().name() == "java.lang.String")
}

/// SpotBugs reports nothing for a class file with more methods than this.
const MOST_METHODS: usize = 1000;

/// About how many methods the class file holds: declared methods and constructors (one when none is declared), one
/// per lambda and a static initializer when the class needs one.
fn compiled_methods(body: Node) -> usize {
    let members = place::members(body);
    let methods = members
        .iter()
        .filter(|member| member.kind() == "method_declaration")
        .count();
    let constructors = members
        .iter()
        .filter(|member| member.kind().ends_with("constructor_declaration"))
        .count()
        .max(1);
    let initialized = members.iter().any(|member| {
        member.kind() == "static_initializer"
            || (member.kind() == "field_declaration"
                && has_modifier(*member, "static")
                && declarators(*member)
                    .iter()
                    .any(|field| field.child_by_field_name("value").is_some()))
    });
    let mut lambdas = 0;
    let mut stack = children(body);
    while let Some(node) = stack.pop() {
        lambdas += usize::from(node.kind() == "lambda_expression");
        if node.kind() != "class_body" && !TYPE_DECLARATIONS.contains(&node.kind()) {
            stack.extend(children(node));
        }
    }
    methods + constructors + lambdas + usize::from(initialized)
}

pub fn check(context: &Context, class: Node) {
    if !context.wants(&[PATTERN]) || matches!(class.kind(), "interface_declaration" | "annotation_type_declaration") {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let Some(body) = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
    else {
        return;
    };
    let written = lombok::compiled(context, own);
    let utility = written.is_some() && lombok::annotated(context, class, "UtilityClass");
    let statics = static_methods(body, utility);
    let made: Vec<&CompiledMethod> = lombok::written(context, own)
        .filter(|method| visible_static(method))
        .collect();
    let count = written.map_or_else(|| compiled_methods(body), |class| class.methods.len());
    if (statics.is_empty() && made.is_empty()) || count > MOST_METHODS {
        return;
    }
    let Some(info) = context.resolver.index.get(own) else {
        return;
    };
    let index = context.resolver.index;
    let chain = index.superclasses_seen(own);
    if chain
        .last()
        .is_some_and(|last| last != "java.lang.Object" && index.get_seen(last).is_none())
    {
        return;
    }
    let hiding = Hiding {
        context,
        own,
        visible: visible_above(context, &chain),
        binary: names::binary(context, own),
    };
    let known = info.methods.iter().filter(|known| known.is_static || utility);
    if hiding.check_declared(&statics, known) {
        hiding.check_generated(class, &made);
    }
}

/// The static methods written in a class that are not private; every method of a utility class is static.
fn static_methods(body: Node, utility: bool) -> Vec<Node> {
    place::members(body)
        .into_iter()
        .filter(|member| {
            member.kind() == "method_declaration"
                && (utility || has_modifier(*member, "static"))
                && !has_modifier(*member, "private")
        })
        .collect()
}

/// A static method of a superclass: the class that declares it, its parameters and what it returns.
type Inherited<'h> = (&'h String, Vec<Type>, Type);

/// The static methods of the superclasses by name; `chain` starts with the class itself.
fn visible_above<'h>(context: &Context, chain: &'h [String]) -> HashMap<String, Vec<Inherited<'h>>> {
    let index = context.resolver.index;
    let mut visible: HashMap<String, Vec<Inherited>> = HashMap::new();
    for holder in chain.iter().skip(1) {
        let declared = index
            .get_seen(holder)
            .map_or_default(|holder| holder.methods.as_slice());
        for other in declared.iter().filter(|other| other.is_static) {
            let inherited = (holder, other.parameters.clone(), other.returns.erased());
            visible.entry(other.name.clone()).or_default().push(inherited);
        }
        for other in lombok::written(context, holder).filter(|method| is_static(method)) {
            if let Some((parameters, returns)) = descriptor_method(&other.descriptor) {
                let inherited = (holder, parameters, returns.erased());
                visible.entry(other.name.clone()).or_default().push(inherited);
            }
        }
    }
    visible
}

/// One class and the static methods it can hide.
struct Hiding<'c, 'a> {
    context: &'c Context<'a>,
    own: &'c str,
    visible: HashMap<String, Vec<Inherited<'c>>>,
    binary: String,
}

impl Hiding<'_, '_> {
    /// Checks the methods written in the class; says whether SpotBugs goes on after them.
    fn check_declared<'m>(&self, statics: &[Node], known: impl Iterator<Item = &'m Method>) -> bool {
        let mut mine: HashMap<&str, Vec<&Method>> = HashMap::new();
        for known in known.filter(|known| self.visible.contains_key(known.name.as_str())) {
            mine.entry(known.name.as_str()).or_default().push(known);
        }
        for method in statics {
            let hidden = self.hidden_by(*method, &mine);
            if hidden.is_empty() {
                continue;
            }
            if has_modifier(*method, "native") {
                return false;
            }
            if let Some(line) = lines::method_start(self.context, *method) {
                let label = names::method(self.context, self.own, *method, None);
                report(self.context, (*method, line), &label, &self.binary, &hidden);
            }
        }
        true
    }

    /// The superclasses with a static method that this declared one hides.
    fn hidden_by(&self, method: Node, mine: &HashMap<&str, Vec<&Method>>) -> Vec<&String> {
        let name = method
            .child_by_field_name("name")
            .map_or_default(|name| self.context.text(name));
        let (Some(candidates), Some(declared)) = (self.visible.get(name), mine.get(name)) else {
            return Vec::new();
        };
        let (erased, _, _) = self
            .context
            .resolver
            .parameters(method.child_by_field_name("parameters"));
        declared
            .iter()
            .find(|known| known.parameters == erased)
            .filter(|_| !is_main(name, &erased))
            .map_or_default(|known| hidden_in(candidates, &known.parameters, &known.returns.erased()))
    }

    /// Checks the methods Lombok adds to the class.
    fn check_generated(&self, class: Node, made: &[&CompiledMethod]) {
        for method in made {
            let (Some(candidates), Some((parameters, returns)), Some(line)) = (
                self.visible.get(&method.name),
                descriptor_method(&method.descriptor),
                method.entry_line,
            ) else {
                continue;
            };
            if !is_main(&method.name, &parameters) {
                let label = lombok::label(self.context, self.own, method);
                let hidden = hidden_in(candidates, &parameters, &returns.erased());
                report(self.context, (class, line), &label, &self.binary, &hidden);
            }
        }
    }
}

/// SpotBugs hides a superclass's private static too, so a holder's candidates only need to be static.
fn is_static(method: &CompiledMethod) -> bool {
    method.access & ACC_STATIC != 0 && !method.name.starts_with('<')
}

fn visible_static(method: &CompiledMethod) -> bool {
    method.access & ACC_STATIC != 0 && method.access & ACC_PRIVATE == 0 && !method.name.starts_with('<')
}

fn hidden_in<'h>(candidates: &[(&'h String, Vec<Type>, Type)], parameters: &[Type], returns: &Type) -> Vec<&'h String> {
    let mut hidden: Vec<&String> = Vec::new();
    for (holder, theirs, result) in candidates {
        if theirs.as_slice() == parameters && result == returns && !hidden.contains(holder) {
            hidden.push(holder);
        }
    }
    hidden
}

fn report(context: &Context, (at, line): (Node, usize), label: &str, binary: &str, hidden: &[&String]) {
    let open = label.find('(').unwrap_or(label.len());
    let signature = &label[label[..open].rfind('.').map_or(0, |dot| dot + 1)..];
    let mine = simple_name(binary);
    for holder in hidden {
        let theirs = names::binary(context, holder);
        let message = format!(
            "The method '{signature}' in class '{mine}' hides a method in class '{}'. Declare the respective methods non-static or private to eradicate the problem.",
            simple_name(&theirs)
        );
        let place = format!("{}@{theirs}", place::function(label));
        context.report_listed(
            PATTERN,
            at,
            line,
            message,
            place,
            2,
            vec![
                signature.to_string(),
                mine.to_string(),
                simple_name(&theirs).to_string(),
            ],
        );
    }
}
