//! The doc comment Lombok leaves on a field it writes accessors from. Each getter, setter, wither or builder setter it
//! writes copies the field's comment and registers a clean-up that strips the field's own: the `--- GETTER ---` style
//! sections, then the `@return` lines (getter) or the `@param` lines (setter kinds), unless the accessor took its text
//! from a section of its own. The new comment reports every position at the start of the field, and Error Prone
//! reports nothing on it when the field's first modifier is a field-level accessor annotation, which Lombok removes.
use super::Context;
use super::doc::Comment;
use crate::engine::source::ancestor;
use crate::java::types::compiled::{ACC_STATIC, CompiledClass, CompiledMethod, shown_parameters};
use fancy_regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

/// What Lombok does to a documented field's comment.
pub enum FieldDoc {
    /// It writes no accessor that copies the comment: javac's comment stays.
    Kept,
    /// The comment Lombok sets.
    Rewritten(Comment),
    /// The engine cannot tell: the file is left to Error Prone.
    Unknown,
    /// Lombok sets a comment Error Prone reports nothing on.
    Unreported,
}

const FIELD_ACCESSORS: &[&str] = &[
    "lombok.Getter",
    "lombok.Setter",
    "lombok.With",
    "lombok.experimental.Wither",
    "lombok.experimental.WithBy",
];
const TYPES: &[&str] = &[
    "class_declaration",
    "enum_declaration",
    "record_declaration",
    "interface_declaration",
];
const SPACE: &str = r"[ \t\n\x0B\x0C\r]";

static SECTION: LazyLock<Regex> = LazyLock::new(|| {
    let name = "([Gg][Ee][Tt][Tt][Ee][Rr]|[Ss][Ee][Tt][Tt][Ee][Rr]|[Ww][Ii][Tt][Hh](?:[Ee][Rr])?)";
    let s = SPACE;
    Regex::new(&format!(
        r"(?m)^{s}*\**{s}*[-*][-*]+{s}*{name}{s}*[-*][-*]+{s}*\**{s}*$"
    ))
    .expect("section pattern")
});
static PARAM: LazyLock<Regex> = LazyLock::new(|| tag("@[Pp][Aa][Rr][Aa][Mm](?:[Ee][Tt][Ee][Rr])?"));
static RETURN: LazyLock<Regex> = LazyLock::new(|| tag("@[Rr][Ee][Tt][Uu][Rr][Nn][Ss]?"));

/// Lombok's `JavadocTag` pattern: a line with the tag, up to the next line that starts with a tag or the end.
fn tag(name: &str) -> Regex {
    let s = SPACE;
    Regex::new(&format!(
        r"(?ms){s}?^[ \t]*\**[ \t]*{name}.*?(?={s}^{s}*\**{s}*@|\n?\z)"
    ))
    .expect("tag pattern")
}

/// Java's `String.trim`.
fn trim(text: &str) -> &str {
    text.trim_matches(|character: char| character <= ' ')
}

fn strip_sections(text: &str) -> Option<String> {
    match SECTION.find(text).ok()? {
        Some(found) => Some(text[..found.start()].to_string()),
        None => Some(text.to_string()),
    }
}

fn strip_lines(text: &str, pattern: &Regex) -> Option<String> {
    Some(trim(&pattern.try_replacen(text, 0, "").ok()?).to_string())
}

/// One accessor's clean-up: the sections go, then its lines unless it took its text from a section.
fn clean_up(text: String, sectioned: bool, lines: &Regex) -> Option<String> {
    if text.is_empty() {
        return Some(text);
    }
    let text = strip_sections(&text)?;
    if sectioned {
        Some(text)
    } else {
        strip_lines(&strip_sections(&text)?, lines)
    }
}

/// The comment after the clean-ups of the accessors written: a getter's and the first registered setter kind's.
/// Lombok runs them in no fixed order; none when the two orders give different comments.
fn cleaned(text: String, getter: Option<bool>, setter: Option<bool>) -> Option<String> {
    let getter_first = |text: String| {
        let text = match getter {
            Some(sectioned) => clean_up(text, sectioned, &RETURN)?,
            None => text,
        };
        match setter {
            Some(sectioned) => clean_up(text, sectioned, &PARAM),
            None => Some(text),
        }
    };
    let setter_first = |text: String| {
        let text = match setter {
            Some(sectioned) => clean_up(text, sectioned, &PARAM)?,
            None => text,
        };
        match getter {
            Some(sectioned) => clean_up(text, sectioned, &RETURN),
            None => Some(text),
        }
    };
    let one = getter_first(text.clone())?;
    (one == setter_first(text)?).then_some(one)
}

/// Whether the comment has a section the accessor takes its text from.
fn has_section(text: &str, names: &[&str]) -> bool {
    let mut at = 0;
    while let Ok(Some(found)) = SECTION.captures_from_pos(text, at) {
        let Some(whole) = found.get(0) else { return false };
        if found
            .get(1)
            .is_some_and(|name| names.iter().any(|wanted| name.as_str().eq_ignore_ascii_case(wanted)))
        {
            return true;
        }
        at = if whole.end() > whole.start() {
            whole.end()
        } else {
            whole.end() + 1
        };
        if at > text.len() {
            return false;
        }
    }
    false
}

/// The accessors Lombok wrote from a field, as copy modes: `getter` and the section-based flag of the setter kinds.
struct Written {
    getter: Option<bool>,
    setters: Vec<bool>,
}

/// The names Lombok gives a field's wither and `@WithBy` method: `with` and the name capitalized, without `is` for
/// a boolean.
fn wither_names(field: &str, descriptor: &str) -> Vec<String> {
    let capitalized = |name: &str| {
        name.chars()
            .next()
            .map(|first| first.to_uppercase().chain(name.chars().skip(1)).collect::<String>())
    };
    let mut bases = vec![field];
    if descriptor == "Z"
        && field.len() > 2
        && field.starts_with("is")
        && field[2..].starts_with(|c: char| c.is_uppercase())
    {
        bases.push(&field[2..]);
    }
    bases
        .into_iter()
        .filter_map(capitalized)
        .flat_map(|base| [format!("with{base}"), format!("with{base}By")])
        .collect()
}

/// Methods Lombok writes that read or store a single field without being accessors of it.
const NOT_ACCESSORS: &[&str] = &[
    "<init>",
    "<clinit>",
    "toString",
    "hashCode",
    "equals",
    "canEqual",
    "toBuilder",
];

/// The accessors Lombok wrote from a field; none when a method Lombok wrote looks like an accessor of no field
/// (accessor prefixes from configuration rename them).
fn written(
    text: &str,
    class: &CompiledClass,
    members: &[(&String, &CompiledClass)],
    field: &DocumentedField,
) -> Option<Written> {
    let mut found = Written {
        getter: None,
        setters: Vec::new(),
    };
    let is_accessor = |method: &&CompiledMethod| method.generated && !NOT_ACCESSORS.contains(&method.name.as_str());
    for method in class.methods.iter().filter(is_accessor) {
        match field.accessor(class, method)? {
            Accessor::Getter => found.getter = Some(has_section(text, &["GETTER"])),
            Accessor::Setter => found.setters.push(has_section(text, &["SETTER"])),
            Accessor::Wither => found.setters.push(has_section(text, &["WITH", "WITHER"])),
            Accessor::WitherBy => found.setters.push(false),
            Accessor::Other => {}
        }
    }
    for (name, member) in members.iter().filter(|_| field.is_built) {
        let builder_type = object_descriptor(name);
        let is_written = |method: &&CompiledMethod| {
            (method.generated || member.generated)
                && shown_parameters(&method.descriptor).len() == 1
                && returned(method) == builder_type
        };
        for method in member.methods.iter().filter(is_written) {
            let stores = method
                .accesses
                .iter()
                .filter(|access| access.store && access.owner == **name);
            let mut plain = stores.map(|access| access.name.trim_end_matches("$set").trim_end_matches("$value"));
            if plain.any(|stored| class.field(stored).is_none()) {
                return None;
            }
            if method.descriptor == format!("({}){builder_type}", field.descriptor) && field.is_stored(method, name) {
                found.setters.push(has_section(text, &["SETTER"]));
            }
        }
    }
    Some(found)
}

struct DocumentedField<'a> {
    /// The binary name of the class that declares it.
    owner: &'a str,
    name: &'a str,
    descriptor: &'a str,
    /// Whether the class's builder sets it.
    is_built: bool,
}

/// What a method Lombok wrote does with the field.
enum Accessor {
    Getter,
    Setter,
    Wither,
    WitherBy,
    Other,
}

impl DocumentedField<'_> {
    /// None when the method looks like a wither of no field of the class.
    fn accessor(&self, class: &CompiledClass, method: &CompiledMethod) -> Option<Accessor> {
        let descriptor = self.descriptor;
        let returns = returned(method);
        let own_type = object_descriptor(self.owner);
        if method.descriptor == format!("(){descriptor}") && self.is_all_read(method) {
            return Some(Accessor::Getter);
        }
        if shown_parameters(&method.descriptor).len() != 1 {
            return Some(Accessor::Other);
        }
        let takes_value = method.descriptor.starts_with(&format!("({descriptor})"));
        if takes_value && (returns == "V" || returns == own_type) && self.is_stored(method, self.owner) {
            return Some(Accessor::Setter);
        }
        if returns != own_type || !method.name.starts_with("with") || method.access & ACC_STATIC != 0 {
            return Some(Accessor::Other);
        }
        let is_known = class
            .fields
            .iter()
            .any(|other| wither_names(&other.name, &other.descriptor).contains(&method.name));
        if !is_known {
            return None;
        }
        let ours = wither_names(self.name, descriptor);
        Some(match ours.iter().position(|name| *name == method.name) {
            None => Accessor::Other,
            Some(_) if takes_value && ours.iter().step_by(2).any(|name| *name == method.name) => Accessor::Wither,
            Some(_) => Accessor::WitherBy,
        })
    }

    fn is_all_read(&self, method: &CompiledMethod) -> bool {
        let mut accesses = method.accesses.iter();
        !method.accesses.is_empty()
            && accesses.all(|access| !access.store && access.owner == self.owner && access.name == self.name)
    }

    fn is_stored(&self, method: &CompiledMethod, owner: &str) -> bool {
        let is_own = |name: &str| name == self.name || name.strip_suffix("$value") == Some(self.name);
        let mut accesses = method.accesses.iter();
        accesses.any(|access| access.store && access.owner == owner && is_own(&access.name))
    }
}

fn object_descriptor(class: &str) -> String {
    format!("L{};", class.replace('.', "/"))
}

/// The descriptor of what the method returns.
fn returned(method: &CompiledMethod) -> &str {
    method.descriptor.rsplit(')').next().unwrap_or_default()
}

/// What Lombok does to the doc comment of a field declaration, read from the class files of the build.
pub fn field_doc(context: &Context, field: Node, comment: &Comment) -> FieldDoc {
    if !super::lombok_rewrites::asks_for_accessors(context, field) {
        return FieldDoc::Kept;
    }
    let Some(class_node) = ancestor(field, TYPES) else {
        return FieldDoc::Kept;
    };
    let declarators = crate::java::helpers::declarators(field);
    let Some(name) = declarators
        .first()
        .and_then(|declarator| declarator.child_by_field_name("name"))
    else {
        return FieldDoc::Kept;
    };
    let field_name = context.text(name);
    let text: String = comment.text.iter().collect();
    if text.contains(['\u{85}', '\u{2028}', '\u{2029}', '\r']) {
        return FieldDoc::Unknown;
    }
    if text.is_empty() {
        return FieldDoc::Kept;
    }
    let Some(class_name) = context.resolver.scope.names.get(&class_node.id()) else {
        return FieldDoc::Unknown;
    };
    let Some(class) = super::compiled::class(context, class_name) else {
        return FieldDoc::Unknown;
    };
    let own = crate::java::javac::binary(context.resolver.index, class_name);
    let Some(descriptor) = class.field(field_name).map(|field| field.descriptor.clone()) else {
        return FieldDoc::Unknown;
    };
    let members: Vec<(&String, &CompiledClass)> = class
        .members
        .iter()
        .filter_map(|member| context.project.compiled.get(member).map(|compiled| (member, compiled)))
        .collect();
    let is_built =
        super::lombok_rewrites::builds_fields(context, class_node) && !super::lombok_rewrites::singular(context, field);
    let documented = DocumentedField {
        owner: &own,
        name: field_name,
        descriptor: &descriptor,
        is_built,
    };
    let Some(found) = written(&text, class, &members, &documented) else {
        return FieldDoc::Unknown;
    };
    if found.getter.is_none() && found.setters.is_empty() {
        let marks = class.methods.iter().any(|method| method.generated)
            || members
                .iter()
                .any(|(_, member)| member.generated || member.methods.iter().any(|method| method.generated));
        return if marks { FieldDoc::Kept } else { FieldDoc::Unknown };
    }
    if declarators.len() > 1 || found.setters.windows(2).any(|pair| pair[0] != pair[1]) {
        return FieldDoc::Unknown;
    }
    match cleaned(text, found.getter, found.setters.first().copied()) {
        Some(_) if leads_with_written_accessor(context, field, &found) => FieldDoc::Unreported,
        Some(rewritten) => FieldDoc::Rewritten(Comment::rewritten(&rewritten, field.start_byte())),
        None => FieldDoc::Unknown,
    }
}

fn leads_with_written_accessor(context: &Context, field: Node, found: &Written) -> bool {
    let Some(first) = crate::java::helpers::modifiers(field).and_then(|modifiers| modifiers.child(0)) else {
        return false;
    };
    if !super::lombok_rewrites::named(context, first, FIELD_ACCESSORS) {
        return false;
    }
    if first
        .child_by_field_name("arguments")
        .is_some_and(|arguments| context.text(arguments).contains("NONE"))
    {
        return false;
    }
    if super::lombok_rewrites::named(context, first, &["lombok.Getter"]) {
        return found.getter.is_some();
    }
    let setter = super::lombok_rewrites::named(context, first, &["lombok.Setter"]);
    !found.setters.is_empty() && !(setter && crate::java::helpers::has_modifier(field, "final"))
}

#[cfg(test)]
mod tests {
    use super::{cleaned, has_section};

    #[test]
    fn clean_ups_give_what_lombok_gives() {
        let text = "The id.\n@param id the id\n@return the id\n";
        assert_eq!(
            cleaned(text.to_string(), Some(false), None).as_deref(),
            Some("The id.\n@param id the id")
        );
        assert_eq!(
            cleaned(text.to_string(), None, Some(false)).as_deref(),
            Some("The id.\n@return the id")
        );
        assert_eq!(
            cleaned(text.to_string(), Some(false), Some(false)).as_deref(),
            Some("The id.")
        );
        let sectioned = "The note.\n\n--- GETTER ---\nOwn text.\n@return the note\n";
        assert!(has_section(sectioned, &["GETTER"]) && !has_section(sectioned, &["SETTER"]));
        assert_eq!(
            cleaned(sectioned.to_string(), Some(true), None).as_deref(),
            Some("The note.\n")
        );
        assert!(has_section("---- Wither ----\n", &["WITH", "WITHER"]));
        let tags = "*\t@RETURN y---- Wither ----\ntext @return mid";
        assert_eq!(cleaned(tags.to_string(), Some(false), None).as_deref(), Some(""));
    }

    #[test]
    fn clean_ups_that_depend_on_their_order_are_unknown() {
        assert_eq!(
            cleaned(
                "@param y @param q\n\n * \n\n@return x@parameter z".to_string(),
                Some(false),
                Some(false)
            ),
            None
        );
    }
}
