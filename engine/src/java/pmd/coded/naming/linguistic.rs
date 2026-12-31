//! PMD's `LinguisticNamingRule`: names that promise a type the declaration does not have.
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::message::written_type;
use crate::java::pmd::coded::{design::paths::camel_word, hit_with};
use crate::java::types::model::Type;

const BOOLEAN_PREFIXES: &[&str] = &["is", "has", "can", "have", "will", "should"];
const TRANSFORMS: &[&str] = &["to", "as"];

pub fn linguistic_naming(ctx: &Ctx, out: &mut Vec<Hit>) {
    let ignored = ctx.property_list("ignoredAnnotations", &["java.lang.Override"]);
    let rule = Methods {
        ctx,
        prefixes: ctx.property_list("booleanMethodPrefixes", BOOLEAN_PREFIXES),
        transforms: ctx.property_list("transformMethodNames", TRANSFORMS),
    };
    for &method in ctx.all("MethodDeclaration") {
        if !ignored.iter().any(|name| ctx.annotation_present(method, name)) {
            rule.check(method, out);
        }
    }
    let prefixes = ctx.property_list("booleanFieldPrefixes", BOOLEAN_PREFIXES);
    let kinds = [
        ("checkFields", "FieldDeclaration", "field"),
        ("checkVariables", "LocalVariableDeclaration", "variable"),
    ];
    for (property, declaration, kind) in kinds {
        if ctx.property_flag(property, true) {
            let declarations = ctx.all(declaration).iter();
            out.extend(declarations.flat_map(|at| variables(ctx, (*at, kind), &prefixes)));
        }
    }
}

fn saying(node: u32, message: &str, args: &[&str]) -> Hit {
    Hit {
        message: Some(format!("Linguistics Antipattern - The {message}")),
        ..hit_with(node, args)
    }
}

fn shown(ctx: &Ctx, written: u32) -> String {
    let mut out = String::new();
    written_type(ctx, written, &mut out);
    out
}

fn is_boolean(ctx: &Ctx, written: u32) -> bool {
    let names = [
        "java.util.concurrent.atomic.AtomicBoolean",
        "java.util.function.Predicate",
    ];
    let is_boxed = |name: &str| name == "java.lang.Boolean";
    matches!(ctx.type_of(written), Some(Type::Primitive("boolean")))
        || matches!(ctx.symbolic_type(written), Some(Type::Class(name, _)) if is_boxed(&name))
        || names.iter().any(|name| ctx.type_is(written, name))
}

fn variables(ctx: &Ctx, (declaration, kind): (u32, &str), prefixes: &[String]) -> Vec<Hit> {
    let Some(written) = ctx.declared_type(declaration) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for declarator in ctx.kids_named(declaration, "VariableDeclarator") {
        let name = ctx
            .kid(declarator, "VariableId")
            .map_or_default(|id| ctx.text(id, "Name"));
        let promises = prefixes.iter().filter(|prefix| camel_word(&name, prefix)).count();
        if promises > 0 && !is_boolean(ctx, written) {
            let message = format!("{kind} ''{{0}}'' indicates linguistically it is a boolean, but it is ''{{1}}''");
            let one = || saying(declarator, &message, &[&name, &shown(ctx, written)]);
            found.extend(std::iter::repeat_with(one).take(promises));
        }
    }
    found
}

struct Methods<'c, 'm, 'a, 't> {
    ctx: &'c Ctx<'m, 'a, 't>,
    prefixes: Vec<String>,
    transforms: Vec<String>,
}

impl Methods<'_, '_, '_, '_> {
    fn check(&self, method: u32, out: &mut Vec<Hit>) {
        let ctx = self.ctx;
        let name = ctx.text(method, "Name");
        let is_on = |property: &str| ctx.property_flag(property, property != "checkTransformMethods");
        let mut say = |message: &str| out.push(saying(method, message, &[&name]));
        if !ctx.is_void(method) {
            if is_on("checkSetters") && camel_word(&name, "set") && !self.returns_own_type(method) {
                say("setter ''{0}'' should not return any type except void linguistically");
            }
            if is_on("checkBooleanMethod") {
                out.extend(self.not_boolean(method, &name));
            }
            return;
        }
        if is_on("checkGetters") && camel_word(&name, "get") {
            say("getter ''{0}'' should not return void linguistically");
        }
        let transform = "transform method ''{0}'' should not return void linguistically";
        let first = first_word(&name).to_lowercase();
        if is_on("checkPrefixedTransformMethods") && self.transforms.contains(&first) {
            say(transform);
        }
        let mut infixes = self.transforms.iter().map(|infix| capitalized(infix));
        if is_on("checkTransformMethods") && infixes.any(|infix| has_word(&name, &infix)) {
            say(transform);
        }
    }

    fn not_boolean(&self, method: u32, name: &str) -> Vec<Hit> {
        let ctx = self.ctx;
        let returned = ctx.kids(method).iter().copied().find(|kid| ctx.type_node(*kid));
        let Some(returned) = returned.filter(|returned| !is_boolean(ctx, *returned)) else {
            return Vec::new();
        };
        let message = "method ''{0}'' indicates linguistically it returns a boolean, but it returns ''{1}''";
        let promises = self.prefixes.iter().filter(|prefix| camel_word(name, prefix));
        promises
            .map(|_| saying(method, message, &[name, &shown(ctx, returned)]))
            .collect()
    }

    /// Whether a method returns the type that declares it, with the type variables of the declaration as arguments.
    fn returns_own_type(&self, method: u32) -> bool {
        let ctx = self.ctx;
        let returned = ctx.kids(method).iter().copied().find(|kid| ctx.type_node(*kid));
        let owner = ctx.enclosing_type(method);
        let own = owner.and_then(|owner| ctx.class_name(owner));
        let (Some(owner), Some(own), Some(returned)) = (owner, own, returned) else {
            return false;
        };
        let Some(Type::Class(name, arguments)) = ctx.symbolic_type(returned) else {
            return false;
        };
        let declared = |declaration: u32| {
            let parameters = ctx
                .kid(declaration, "TypeParameters")
                .map_or_default(|list| ctx.kids(list));
            let names = parameters.iter().map(|parameter| ctx.text(*parameter, "Name"));
            names.collect::<Vec<String>>()
        };
        let (variables, hidden) = (declared(owner), declared(method));
        let is_same = |(argument, variable): (&Type, &String)| {
            !hidden.contains(variable) && *argument == Type::Variable(variable.clone())
        };
        name == own
            && arguments.len() == variables.len()
            && arguments.iter().zip(&variables).all(is_same)
            && ctx.outer_arguments(returned, &name) == ctx.outer_arguments_here(owner, &name)
    }
}

/// The first part of a name as `StringUtils.splitByCharacterTypeCamelCase` splits it.
fn first_word(name: &str) -> &str {
    let mut signs = name.char_indices().map(|(at, sign)| (at, Sign::of(sign)));
    let Some((_, mut kind)) = signs.next() else { return name };
    let mut previous = 0;
    for (at, next) in signs {
        if next != kind {
            let is_word_start = kind == Sign::Upper && next == Sign::Lower;
            if !is_word_start {
                return &name[..at];
            }
            if previous > 0 {
                return &name[..previous];
            }
            kind = next;
        }
        previous = at;
    }
    name
}

#[derive(Clone, Copy, PartialEq)]
enum Sign {
    Upper,
    Lower,
    Digit,
    Other(char),
}

impl Sign {
    fn of(sign: char) -> Sign {
        match sign {
            _ if sign.is_uppercase() => Sign::Upper,
            _ if sign.is_lowercase() => Sign::Lower,
            _ if sign.is_numeric() => Sign::Digit,
            '_' | '$' => Sign::Other(sign),
            _ => Sign::Other('a'),
        }
    }
}

fn capitalized(word: &str) -> String {
    let mut signs = word.chars();
    let first = signs.next().map_or_default(|first| first.to_uppercase().to_string());
    first + signs.as_str()
}

/// PMD's `containsCamelCaseWord`: only the first place of the word in the name counts.
fn has_word(name: &str, word: &str) -> bool {
    name.find(word)
        .is_some_and(|at| name[at + word.len()..].chars().next().is_none_or(char::is_uppercase))
}
