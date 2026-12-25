//! What Error Prone's `Inliner` reads from the method a use resolves to: the values of its `@InlineMe` annotation and
//! the message, which names the method's class without its package.
use super::super::Context;
use crate::java::types::annotation_values::{Element, Kept};
use crate::java::types::model::Method;

/// The values of an `@InlineMe` annotation, each import once, in the order written.
pub struct Inline {
    pub replacement: String,
    pub imports: Vec<String>,
    pub static_imports: Vec<String>,
}

/// The engine cannot tell what Error Prone does with the use: the file goes back to Error Prone.
pub struct Unknown;

fn simple(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

/// `hasDirectAnnotationWithSimpleName(symbol, "InlineMe")`.
pub fn marked(method: &Method) -> bool {
    method.detail.annotations.iter().any(|name| simple(name) == "InlineMe")
}

fn kept<'m>(method: &'m Method, name: &str) -> Vec<&'m Kept> {
    method
        .detail
        .kept
        .iter()
        .filter(|kept| simple(&kept.name) == name)
        .collect()
}

/// The strings once each, as the `ImmutableSet` of `InlineMeData` keeps them.
fn strings(context: &Context, class: &str, element: Option<&Element>) -> Result<Vec<String>, Unknown> {
    let mut unique: Vec<String> = Vec::new();
    for value in listed(context, class, element)? {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    Ok(unique)
}

/// `MoreAnnotations.asStrings`: a string, or the strings of an array; an element the engine cannot read is unknown.
fn listed(context: &Context, class: &str, element: Option<&Element>) -> Result<Vec<String>, Unknown> {
    let one = |element: &Element| match element {
        Element::Text(_) | Element::Constant(_) => context.resolver.index.element_text(class, element).ok_or(Unknown),
        _ => Err(Unknown),
    };
    Ok(match element {
        None => Vec::new(),
        Some(Element::Array(values)) => values.iter().map(one).collect::<Result<Vec<_>, _>>()?,
        Some(value) => vec![one(value)?],
    })
}

/// `InlineMeData.createFromSymbol` for a marked method: `None` when the annotation sets no string `replacement`.
/// Error Prone takes the only declaration annotation named `InlineMe` and fails on none or several.
pub fn inline(context: &Context, class: &str, method: &Method) -> Result<Option<Inline>, Unknown> {
    let [annotation] = kept(method, "InlineMe")[..] else {
        return Err(Unknown);
    };
    let replacement = match annotation.get("replacement") {
        None | Some(Element::Class(_) | Element::Enum | Element::Array(_) | Element::Annotation) => return Ok(None),
        Some(value @ (Element::Text(_) | Element::Constant(_))) => {
            context.resolver.index.element_text(class, value).ok_or(Unknown)?
        }
        Some(Element::Other) => return Err(Unknown),
    };
    let imports = strings(context, class, annotation.get("imports"))?;
    let static_imports = strings(context, class, annotation.get("staticImports"))?;
    Ok(Some(Inline {
        replacement,
        imports,
        static_imports,
    }))
}

/// `replaceFirst(package + ".", "")`: the package is a regular expression, so each `.` stands for any character and
/// the first match anywhere in the name goes; an unnamed package takes the name's first character.
fn without_package(class: &str, package: &str) -> String {
    let pattern: Vec<char> = format!("{package}.").chars().collect();
    let name: Vec<char> = class.chars().collect();
    let line_end = |character: char| matches!(character, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let fits = |at: usize| {
        pattern.iter().enumerate().all(|(offset, wanted)| {
            name.get(at + offset).is_some_and(|found| {
                if *wanted == '.' {
                    !line_end(*found)
                } else {
                    found == wanted
                }
            })
        })
    };
    match (0..name.len()).find(|at| fits(*at)) {
        Some(at) => name[..at].iter().chain(&name[at + pattern.len()..]).collect(),
        None => class.to_string(),
    }
}

/// The reason of `@InlineMeValidationDisabled`, which Error Prone requires to be exactly one string.
fn unvalidated(context: &Context, class: &str, method: &Method) -> Result<Option<String>, Unknown> {
    if !method
        .detail
        .annotations
        .iter()
        .any(|name| simple(name) == "InlineMeValidationDisabled")
    {
        return Ok(None);
    }
    let [annotation] = kept(method, "InlineMeValidationDisabled")[..] else {
        return Err(Unknown);
    };
    match listed(context, class, annotation.get("value"))?.as_slice() {
        [reason] => Ok(Some(reason.clone())),
        _ => Err(Unknown),
    }
}

/// `Api.message()`: "Migrate (via inlining) away from [deprecated ]`Class.method()`.", and the reason of an
/// unvalidated inlining. A local or anonymous class, or a package with a `$`, is left to Error Prone.
pub fn message(context: &Context, class: &str, method: &Method) -> Result<String, Unknown> {
    if class
        .split('.')
        .any(|part| part.starts_with(|first: char| first.is_ascii_digit()))
    {
        return Err(Unknown);
    }
    let package = context
        .resolver
        .index
        .get(class)
        .map(|info| info.package.clone())
        .ok_or(Unknown)?;
    if package.contains('$') {
        return Err(Unknown);
    }
    let deprecated = method
        .detail
        .annotations
        .iter()
        .any(|name| name == "java.lang.Deprecated");
    let note = unvalidated(context, class, method)?
        .map(|reason| format!(" NOTE: this is an unvalidated inlining! Reasoning: {reason}"))
        .unwrap_or_default();
    let shown = without_package(class, &package);
    Ok(format!(
        "Migrate (via inlining) away from {}`{shown}.{}()`.{note}",
        if deprecated { "deprecated " } else { "" },
        method.name
    ))
}

#[cfg(test)]
mod tests {
    use super::without_package;

    #[test]
    fn the_package_is_a_pattern() {
        assert_eq!(without_package("com.foo.Api.Inner", "com.foo"), "Api.Inner");
        assert_eq!(without_package("J6Ii40", ""), "6Ii40");
        assert_eq!(without_package("Helper", "p"), "Helr");
        assert_eq!(without_package("comxfooyApi", "com.foo"), "Api");
        assert_eq!(without_package("Api", "zzz"), "Api");
    }
}
