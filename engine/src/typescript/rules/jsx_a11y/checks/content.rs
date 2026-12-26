//! The rules on what an element says to a screen reader: `alt-text`, `anchor-has-content`, `heading-has-content`,
//! `img-redundant-alt`, `anchor-ambiguous-text`, `html-has-lang`, `iframe-has-title`, `anchor-is-valid` and
//! `media-has-caption`, with their default options.
use super::Tag;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V};
use crate::typescript::rules::jsx_a11y::props::{
    Prop, element_type, get_prop, has_any_prop, literal_prop_value, prop_value,
};
use crate::typescript::rules::jsx_a11y::traits::labels::{accessible_text, has_accessible_child};
use crate::typescript::rules::jsx_a11y::traits::roles::is_presentation_role;
use crate::typescript::rules::jsx_a11y::traits::state::is_hidden;
use crate::typescript::rules::jsx_a11y::{Checked, Run};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

const AMBIGUOUS: [&str; 5] = ["click here", "here", "link", "a link", "learn more"];
const DOCS: &str =
    "Learn more: https://github.com/es-tooling/eslint-plugin-jsx-a11y-x/blob/HEAD/docs/rules/anchor-is-valid.md";
const AREA: &str = "Each area of an image map must have a text alternative through the `alt`, `aria-label`, or `aria-labelledby` prop.";
const IMAGE_INPUT: &str = "<input> elements with type=\"image\" must have a text alternative through the `alt`, `aria-label`, or `aria-labelledby` prop.";

pub fn opening(run: &mut Run, tag: &Tag) {
    run.attempt("jsx-a11y/alt-text", |run| alt_text(run, tag));
    run.attempt("jsx-a11y/anchor-has-content", |run| anchor_content(run, tag));
    run.attempt("jsx-a11y/heading-has-content", |run| heading_content(run, tag));
    run.attempt("jsx-a11y/img-redundant-alt", |run| redundant_alt(run, tag));
    run.attempt("jsx-a11y/anchor-ambiguous-text", |run| ambiguous_text(run, tag));
    run.attempt("jsx-a11y/html-has-lang", |run| html_lang(run, tag));
    run.attempt("jsx-a11y/iframe-has-title", |run| iframe_title(run, tag));
    run.attempt("jsx-a11y/anchor-is-valid", |run| anchor_valid(run, tag));
}

pub fn element(run: &mut Run, node: Node, tag: &Tag) {
    run.attempt("jsx-a11y/media-has-caption", |run| caption(run, node, tag));
}

fn parent<'v>(tag: &Tag<'v>) -> Result<Node<'v>, Unsure> {
    tag.node.parent().filter(|parent| parent.is("JSXElement")).ok_or(Unsure)
}

/// `ariaLabelHasValue`.
fn has_value(prop: Option<Prop>) -> Result<bool, Unsure> {
    Ok(!matches!(prop_value(prop)?, V::Undefined) && prop_value(prop)? != V::text(""))
}

fn has_label(tag: &Tag) -> Result<bool, Unsure> {
    let label = get_prop(&tag.attributes, "aria-label")?;
    let labelled_by = get_prop(&tag.attributes, "aria-labelledby")?;
    Ok(has_value(label)? || has_value(labelled_by)?)
}

/// Whether an `alt` prop gives text, or the empty text: an `alt` written without a value does not.
fn alt_given(alt: Prop) -> Result<bool, Unsure> {
    let value = prop_value(Some(alt))?;
    let without_value = matches!(alt, Prop::Attribute(_)) && alt.value_node().is_none();
    Ok((value.truthy() && !without_value) || value == V::text(""))
}

fn alt_text(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let attributes = &tag.attributes;
    let message = match kind {
        "img" => match get_prop(attributes, "alt")? {
            Some(alt) if alt_given(alt)? => return Ok(()),
            Some(_) => format!("Invalid alt value for {kind}. Use alt=\"\" for presentational images."),
            None => match missing_alt(tag)? {
                Some(message) => message,
                None => return Ok(()),
            },
        },
        "object" => {
            let labelled = has_label(tag)?;
            let titled = literal_prop_value(get_prop(attributes, "title")?)?.truthy();
            if labelled || titled || has_accessible_child(parent(tag)?)? {
                return Ok(());
            }
            "Embedded <object> elements must have alternative text by providing inner text, aria-label or aria-labelledby props.".into()
        }
        "area" | "input" => {
            if kind == "input" && prop_value(get_prop(attributes, "type")?)? != V::text("image") {
                return Ok(());
            }
            if has_label(tag)? || get_prop(attributes, "alt")?.map(alt_given).transpose()? == Some(true) {
                return Ok(());
            }
            if kind == "area" {
                AREA.into()
            } else {
                IMAGE_INPUT.into()
            }
        }
        _ => return Ok(()),
    };
    run.report("jsx-a11y/alt-text", tag.node, message);
    Ok(())
}

/// What `alt-text` says about an `img` without `alt`: `None` when an ARIA label stands in for it.
fn missing_alt(tag: &Tag) -> Result<Option<String>, Unsure> {
    let attributes = &tag.attributes;
    if is_presentation_role(attributes)? {
        return Ok(Some(
            "Prefer alt=\"\" over a presentational role. First rule of aria is to not use aria if it can be achieved via native HTML.".into(),
        ));
    }
    for name in ["aria-label", "aria-labelledby"] {
        if let Some(prop) = get_prop(attributes, name)? {
            return Ok((!has_value(Some(prop))?).then(|| {
                format!(
                    "The {name} attribute must have a value. The alt attribute is preferred over {name} for images."
                )
            }));
        }
    }
    Ok(Some(format!(
        "{} elements must have an alt prop, either with meaningful text, or an empty string for decorative images.",
        tag.kind()?
    )))
}

fn anchor_content(run: &mut Run, tag: &Tag) -> Checked {
    if tag.kind()? != "a"
        || has_accessible_child(parent(tag)?)?
        || has_any_prop(&tag.attributes, &["title", "aria-label"])?
    {
        return Ok(());
    }
    run.report(
        "jsx-a11y/anchor-has-content",
        tag.node,
        "Anchors must have content and the content must be accessible by a screen reader.".into(),
    );
    Ok(())
}

fn heading_content(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    if !["h1", "h2", "h3", "h4", "h5", "h6"].contains(&kind)
        || has_accessible_child(parent(tag)?)?
        || is_hidden(kind, &tag.attributes)?
    {
        return Ok(());
    }
    run.report(
        "jsx-a11y/heading-has-content",
        tag.node,
        "Headings must have content and the content must be accessible by a screen reader.".into(),
    );
    Ok(())
}

fn has_redundant_word(text: &str) -> bool {
    let words = ["image", "photo", "picture"];
    if text.chars().any(|character| ('\u{20}'..='\u{7f}').contains(&character)) {
        return text
            .split(is_space)
            .any(|word| words.contains(&word.to_lowercase().as_str()));
    }
    let lower = text.to_lowercase();
    words.iter().any(|word| lower.contains(word))
}

fn redundant_alt(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    if kind != "img" {
        return Ok(());
    }
    let Some(alt) = get_prop(&tag.attributes, "alt")? else {
        return Ok(());
    };
    let value = literal_prop_value(Some(alt))?;
    let visible = !is_hidden(kind, &tag.attributes)?;
    if let V::Str(text) = value
        && visible
        && has_redundant_word(&text)
    {
        let message = "Redundant alt attribute. Screen-readers already announce `img` tags as an image. You don’t need \
                       to use \
                       the words `image`, `photo,` or `picture` (or any specified custom words) in the alt prop.";
        run.report("jsx-a11y/img-redundant-alt", tag.node, message.into());
    }
    Ok(())
}

fn ambiguous_text(run: &mut Run, tag: &Tag) -> Checked {
    if tag.kind()? != "a" || !AMBIGUOUS.contains(&accessible_text(parent(tag)?)?.as_str()) {
        return Ok(());
    }
    let message = format!(
        "Ambiguous text within anchor. Screen reader users rely on link text for context; the words \"{}\" are \
         ambiguous and do not provide enough context.",
        AMBIGUOUS.join("\", \"")
    );
    run.report("jsx-a11y/anchor-ambiguous-text", tag.node, message);
    Ok(())
}

fn html_lang(run: &mut Run, tag: &Tag) -> Checked {
    if tag.kind()? == "html" && !prop_value(get_prop(&tag.attributes, "lang")?)?.truthy() {
        run.report(
            "jsx-a11y/html-has-lang",
            tag.node,
            "<html> elements must have the lang prop.".into(),
        );
    }
    Ok(())
}

fn iframe_title(run: &mut Run, tag: &Tag) -> Checked {
    if tag.kind()? != "iframe" {
        return Ok(());
    }
    if !matches!(prop_value(get_prop(&tag.attributes, "title")?)?, V::Str(title) if !title.is_empty()) {
        run.report(
            "jsx-a11y/iframe-has-title",
            tag.node,
            "<iframe> elements must have a unique title property.".into(),
        );
    }
    Ok(())
}

/// `/^\W*?javascript:/`.
fn is_script_href(text: &str) -> bool {
    text.trim_start_matches(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .starts_with("javascript:")
}

fn anchor_valid(run: &mut Run, tag: &Tag) -> Checked {
    if tag.kind()? != "a" {
        return Ok(());
    }
    let attributes = &tag.attributes;
    let href = prop_value(get_prop(attributes, "href")?)?;
    let spread = attributes.iter().any(|attribute| attribute.is("JSXSpreadAttribute"));
    let on_click = get_prop(attributes, "onClick")?.is_some();
    let prefer_button = format!(
        "Anchor used as a button. Anchors are primarily expected to navigate. Use the button element instead. {DOCS}"
    );
    if href.is_nullish() {
        if !spread {
            let message = if on_click {
                prefer_button
            } else {
                format!(
                    "The href attribute is required for an anchor to be keyboard accessible. Provide a valid, \
                     navigable address as the href \
                     value. If you cannot provide an href, but still need the element to resemble a link, use a button \
                     and change it with appropriate styles. {DOCS}"
                )
            };
            run.report("jsx-a11y/anchor-is-valid", tag.node, message);
        }
        return Ok(());
    }
    if !matches!(&href, V::Str(text) if text.is_empty() || text == "#" || is_script_href(text)) {
        return Ok(());
    }
    let message = if on_click {
        prefer_button
    } else {
        format!(
            "The href attribute requires a valid value to be accessible. Provide a valid, navigable address as the \
             href value. If you \
             cannot provide a valid href, but still need the element to resemble a link, use a button and change it \
             with appropriate styles. {DOCS}"
        )
    };
    run.report("jsx-a11y/anchor-is-valid", tag.node, message);
    Ok(())
}

fn caption(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    if !["audio", "video"].contains(&tag.kind()?)
        || literal_prop_value(get_prop(&tag.attributes, "muted")?)? == V::Bool(true)
    {
        return Ok(());
    }
    let mut tracks = Vec::new();
    for child in node
        .nodes("children")
        .into_iter()
        .filter(|child| child.is("JSXElement"))
    {
        let opening = child.node("openingElement").ok_or(Unsure)?;
        if element_type(opening)? == "track" {
            tracks.push(opening);
        }
    }
    let mut captioned = false;
    for track in tracks {
        captioned = match literal_prop_value(get_prop(&track.nodes("attributes"), "kind")?)? {
            V::Str(kind) => kind.to_lowercase() == "captions",
            value if !value.truthy() => false,
            _ => return Err(Unsure),
        };
        if captioned {
            break;
        }
    }
    if !captioned {
        run.report(
            "jsx-a11y/media-has-caption",
            tag.node,
            "Media elements such as <audio> and <video> must have a <track> for captions.".into(),
        );
    }
    Ok(())
}
