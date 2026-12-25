//! `hoistFormatterFix` (`fixes/reuse/hoist-formatter-fix.mts`): a formatter with written arguments moves to a
//! constant of
//! the module.
mod intl_options;
mod literals;
mod locales;
mod module_top;
mod uses;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of};
use crate::typescript::rules::support::fixes::names::free_name;
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::nodes::{is_function, name_of};
use crate::typescript::rules::support::view::Node;
use intl_options::constructs;
use literals::literal_value;
use locales::is_locale_list;
use module_top::at_module_top;
use uses::{intl_only_constructed, uses_of};

const NAMES: &[(&str, &str)] = &[
    ("Collator", "COLLATOR"),
    ("DateTimeFormat", "DATE_TIME_FORMAT"),
    ("DisplayNames", "DISPLAY_NAMES"),
    ("ListFormat", "LIST_FORMAT"),
    ("NumberFormat", "NUMBER_FORMAT"),
    ("PluralRules", "PLURAL_RULES"),
    ("RelativeTimeFormat", "RELATIVE_TIME_FORMAT"),
    ("Segmenter", "SEGMENTER"),
];
const MODULE_MARKERS: &[&str] = &[
    "ImportDeclaration",
    "ExportNamedDeclaration",
    "ExportDefaultDeclaration",
    "ExportAllDeclaration",
    "TSExportAssignment",
];

fn formatter_of(call: Node) -> Option<(String, &'static str)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let kind = name_of(callee.node("property"))?;
    let (_, base) = NAMES.iter().find(|(name, _)| *name == kind)?;
    Some((kind, base))
}

fn is_module(context: &Context, program: Node) -> bool {
    !context.file.path.to_ascii_lowercase().ends_with(".cjs")
        && program
            .nodes("body")
            .iter()
            .any(|statement| MODULE_MARKERS.contains(&statement.kind()))
}

fn inside_try(call: Node) -> bool {
    call.ancestors()
        .take_while(|ancestor| !is_function(*ancestor))
        .any(|ancestor| ancestor.is("TryStatement"))
}

/// The arguments are written out, and the constructor takes them without throwing.
fn has_valid_arguments(kind: &str, call: Node) -> bool {
    let arguments = call.nodes("arguments");
    let values: Option<Vec<_>> = arguments.into_iter().map(literal_value).collect();
    match values.as_deref() {
        Some([locale]) => is_locale_list(locale) && constructs(kind, call.is("NewExpression"), &[]),
        Some([locale, options]) => {
            is_locale_list(locale)
                && options
                    .fields()
                    .is_some_and(|options| constructs(kind, call.is("NewExpression"), options))
        }
        _ => false,
    }
}

fn hoisted(context: &Context, call: Node) -> Option<Suggestion> {
    let (view, scopes) = context.estree?;
    let program = view.program();
    let (kind, base) = formatter_of(call)?;
    let hoistable = is_module(context, program)
        && !has_comment_in(context, call.start(), call.end())
        && !inside_try(call)
        && has_valid_arguments(&kind, call)
        && intl_only_constructed(scopes);
    if !hoistable {
        return None;
    }
    let uses = uses_of(context, scopes, call)?;
    let sites: Vec<Node> = std::iter::once(call).chain(uses.sites.iter().copied()).collect();
    let name = free_name(scopes, &sites, program, base)?;
    let constant = format!("const {name} = {};", text_of(context, call));
    let mut edits = vec![at_module_top(context, program, &constant)?];
    edits.extend(
        uses.sites
            .iter()
            .map(|site| Edit::replace(site.start(), site.end(), name.as_str())),
    );
    edits.extend(uses.removal);
    Some(Suggestion {
        message_id: "hoistFormatter".to_string(),
        data: Some(vec![("name".to_string(), name)]),
        edits,
    })
}

pub fn hoist_formatter_fix(context: &Context, call: Node) -> Fixes {
    Fixes {
        fix: Vec::new(),
        suggest: hoisted(context, call).into_iter().collect(),
    }
}
