//! `react-single-styling-approach`: one styling approach per project. The approach comes from the rule's
//! `approach` setting, `class-names` when it is empty.
pub mod objects;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::text::is_line_break;
use objects::is_inline_style_object;

const RULE: &str = "react-single-styling-approach";
const SETTING: &str = "react-single-styling-approach.approach";
const STYLESHEET_EXTENSIONS: [&str; 6] = ["css", "scss", "sass", "less", "styl", "pcss"];
const CSS_IN_JS_PREFIXES: [&str; 3] = ["@emotion/", "@linaria/", "styled-components/"];
const CSS_IN_JS_NAMES: [&str; 3] = ["@stitches/react", "goober", "styled-components"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    InlineStyle,
    Stylesheet,
    CssInJs,
}

struct Approach {
    allowed: &'static str,
    form: &'static str,
    banned: [bool; 3],
    inline_sheet: bool,
}

fn approach_named(name: &str) -> Approach {
    match name {
        "css-in-js" => Approach {
            allowed: "styled components (styled-components or Emotion)",
            form: "put them in a styled component, `const Title = styled.h1({ fontSize: 18 })`",
            banned: [true, true, false],
            inline_sheet: false,
        },
        "inline-style" => Approach {
            allowed: "inline `style` objects",
            form: "",
            banned: [false, true, true],
            inline_sheet: false,
        },
        "style-sheet" => Approach {
            allowed: "React Native `StyleSheet.create` styles",
            form: "",
            banned: [true, true, true],
            inline_sheet: true,
        },
        _ => Approach {
            allowed: "`className` with CSS Modules or utility classes",
            form: "put them in a class and pass `className={styles.title}`",
            banned: [true, false, true],
            inline_sheet: false,
        },
    }
}

fn found(kind: Kind) -> &'static str {
    match kind {
        Kind::InlineStyle => "an inline `style` object",
        Kind::Stylesheet => "a stylesheet import",
        Kind::CssInJs => "a CSS-in-JS library",
    }
}

fn message(approach: &Approach, kind: Kind) -> String {
    let allowed = approach.allowed;
    if kind != Kind::InlineStyle {
        return format!(
            "This project styles with {allowed}, not with {}. To change the approach set \"styling\" under \"react\" in nitpicker.config.json.",
            found(kind)
        );
    }
    let tail = "A `style` object stays for values computed at runtime, such as";
    if approach.inline_sheet {
        format!(
            "Style with {allowed}, not an inline `style` object of fixed values: declare `const styles = StyleSheet.create({{ title: {{ fontSize: 18 }} }})` at module level and pass `style={{styles.title}}`. {tail} `{{ opacity: fade }}`. An exception fits only for a one-off."
        )
    } else {
        format!(
            "Style with {allowed}, not an inline `style` object of fixed values: {}. {tail} `{{ width: progress }}`. An exception fits only for a one-off.",
            approach.form
        )
    }
}

/// `stylesheetSpecifier`: a stylesheet extension at the end, or followed by a query that runs to the end of the line.
fn is_stylesheet(source: &str) -> bool {
    source.match_indices('.').any(|(at, _)| {
        let rest = &source[at + 1..];
        STYLESHEET_EXTENSIONS.iter().any(|extension| {
            rest.strip_prefix(extension).is_some_and(|after| {
                after.is_empty()
                    || after
                        .strip_prefix('?')
                        .is_some_and(|query| !query.chars().any(is_line_break))
            })
        })
    })
}

/// `cssInJsSource`.
fn is_css_in_js(source: &str) -> bool {
    CSS_IN_JS_NAMES.contains(&source) || CSS_IN_JS_PREFIXES.iter().any(|prefix| source.starts_with(prefix))
}

fn import_kind(source: &str) -> Option<Kind> {
    if is_stylesheet(source) {
        Some(Kind::Stylesheet)
    } else if is_css_in_js(source) {
        Some(Kind::CssInJs)
    } else {
        None
    }
}

fn is_style_attribute(node: Node) -> bool {
    node.node("name")
        .is_some_and(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("style"))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let approach = approach_named(context.setting(SETTING).unwrap_or(""));
    let mut reports = Vec::new();
    for node in view.nodes() {
        let kind = match node.kind() {
            "JSXAttribute" if is_style_attribute(node) && is_inline_style_object(scopes, node) => {
                Some(Kind::InlineStyle)
            }
            "ImportDeclaration" => node
                .node("source")
                .and_then(|source| source.text("value"))
                .and_then(|text| import_kind(&text)),
            _ => None,
        };
        if let Some(kind) = kind.filter(|kind| approach.banned[*kind as usize]) {
            reports.push((node.start(), node.end(), message(&approach, kind)));
        }
    }
    for (start, end, text) in reports {
        context.report_range(RULE, start, Some(end), text);
    }
}
