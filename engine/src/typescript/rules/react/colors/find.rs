//! `findColor` and `namedColor` of `color-text.mts`.
use super::declarations::{Scan, declared_values, named_values};
use super::forms::{arbitrary_value, function_call, hex_color, whole_function, whole_hex};
use super::text::{Text, encode, exact_word, folded_word, trimmed};

/// What `findColor` knows about the place of the text.
pub struct Context {
    pub whole: bool,
    pub css: bool,
    pub style: bool,
    pub color_position: bool,
}

/// `text.replaceAll(/url\([^)]*\)/giu, '')`.
fn without_urls(text: Text) -> Vec<u32> {
    let mut kept = Vec::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let opening = folded_word(text, index, "url(");
        let closing = opening.and_then(|open| {
            text[open..]
                .iter()
                .position(|code| *code == u32::from(b')'))
                .map(|offset| open + offset)
        });
        match closing {
            Some(close) => index = close + 1,
            None if opening.is_some() => {
                kept.extend_from_slice(&text[index..]);
                break;
            }
            None => {
                kept.push(text[index]);
                index += 1;
            }
        }
    }
    kept
}

/// `text.replaceAll(/\/\*[\s\S]*?\*\//gu, '')`.
fn without_comments(text: Text) -> Vec<u32> {
    let mut kept = Vec::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let closing = exact_word(text, index, "/*").and_then(|open| {
            (open..text.len().saturating_sub(1))
                .find(|at| text[*at] == u32::from(b'*') && text[*at + 1] == u32::from(b'/'))
                .map(|at| at + 2)
        });
        match closing {
            Some(end) => index = end,
            None if exact_word(text, index, "/*").is_some() => {
                kept.extend_from_slice(&text[index..]);
                break;
            }
            None => {
                kept.push(text[index]);
                index += 1;
            }
        }
    }
    kept
}

/// `colorIn`: a hex color, else a function color.
fn color_in(text: Text, css: bool) -> Option<String> {
    let (start, end) = hex_color(text, css).or_else(|| function_call(text))?;
    Some(encode(&text[start..end]))
}

fn declared_color(text: Text, scan: Scan) -> Option<String> {
    declared_values(text, scan)
        .into_iter()
        .find_map(|(start, end)| color_in(&text[start..end], false))
}

fn declared_named_color(text: Text) -> Option<String> {
    named_values(text)
        .into_iter()
        .find_map(|(start, end)| named_color(&text[start..end]))
}

fn whole_color(text: Text, loose: bool) -> Option<String> {
    (whole_hex(text, loose) || whole_function(text)).then(|| encode(text))
}

/// `findColor`.
pub fn find_color(raw: Text, context: &Context) -> Option<String> {
    let urls_removed = without_urls(raw);
    let text = if context.css {
        without_comments(&urls_removed)
    } else {
        urls_removed
    };
    let loose = context.css || context.style || context.color_position;
    if context.whole
        && let Some(color) = whole_color(trimmed(&text), loose)
    {
        return Some(color);
    }
    let embedded = if loose { color_in(&text, context.css) } else { None };
    let scan = if context.css { Scan::Css } else { Scan::Plain };
    let found = embedded
        .or_else(|| arbitrary_value(&text).map(|(start, end)| encode(&text[start..end])))
        .or_else(|| declared_color(&text, scan));
    found.or_else(|| if context.css { declared_named_color(&text) } else { None })
}

/// `namedColor`: the lower-case name when the trimmed text is a CSS color name.
pub fn named_color(text: Text) -> Option<String> {
    let name = encode(trimmed(text)).to_lowercase();
    is_named_color(&name).then_some(name)
}

const NAMED_COLORS: [&str; 148] = [
    "aliceblue",
    "antiquewhite",
    "aqua",
    "aquamarine",
    "azure",
    "beige",
    "bisque",
    "black",
    "blanchedalmond",
    "blue",
    "blueviolet",
    "brown",
    "burlywood",
    "cadetblue",
    "chartreuse",
    "chocolate",
    "coral",
    "cornflowerblue",
    "cornsilk",
    "crimson",
    "cyan",
    "darkblue",
    "darkcyan",
    "darkgoldenrod",
    "darkgray",
    "darkgreen",
    "darkgrey",
    "darkkhaki",
    "darkmagenta",
    "darkolivegreen",
    "darkorange",
    "darkorchid",
    "darkred",
    "darksalmon",
    "darkseagreen",
    "darkslateblue",
    "darkslategray",
    "darkslategrey",
    "darkturquoise",
    "darkviolet",
    "deeppink",
    "deepskyblue",
    "dimgray",
    "dimgrey",
    "dodgerblue",
    "firebrick",
    "floralwhite",
    "forestgreen",
    "fuchsia",
    "gainsboro",
    "ghostwhite",
    "gold",
    "goldenrod",
    "gray",
    "green",
    "greenyellow",
    "grey",
    "honeydew",
    "hotpink",
    "indianred",
    "indigo",
    "ivory",
    "khaki",
    "lavender",
    "lavenderblush",
    "lawngreen",
    "lemonchiffon",
    "lightblue",
    "lightcoral",
    "lightcyan",
    "lightgoldenrodyellow",
    "lightgray",
    "lightgreen",
    "lightgrey",
    "lightpink",
    "lightsalmon",
    "lightseagreen",
    "lightskyblue",
    "lightslategray",
    "lightslategrey",
    "lightsteelblue",
    "lightyellow",
    "lime",
    "limegreen",
    "linen",
    "magenta",
    "maroon",
    "mediumaquamarine",
    "mediumblue",
    "mediumorchid",
    "mediumpurple",
    "mediumseagreen",
    "mediumslateblue",
    "mediumspringgreen",
    "mediumturquoise",
    "mediumvioletred",
    "midnightblue",
    "mintcream",
    "mistyrose",
    "moccasin",
    "navajowhite",
    "navy",
    "oldlace",
    "olive",
    "olivedrab",
    "orange",
    "orangered",
    "orchid",
    "palegoldenrod",
    "palegreen",
    "paleturquoise",
    "palevioletred",
    "papayawhip",
    "peachpuff",
    "peru",
    "pink",
    "plum",
    "powderblue",
    "purple",
    "rebeccapurple",
    "red",
    "rosybrown",
    "royalblue",
    "saddlebrown",
    "salmon",
    "sandybrown",
    "seagreen",
    "seashell",
    "sienna",
    "silver",
    "skyblue",
    "slateblue",
    "slategray",
    "slategrey",
    "snow",
    "springgreen",
    "steelblue",
    "tan",
    "teal",
    "thistle",
    "tomato",
    "turquoise",
    "violet",
    "wheat",
    "white",
    "whitesmoke",
    "yellow",
    "yellowgreen",
];

/// Whether the lower-case name is a CSS color name.
pub fn is_named_color(name: &str) -> bool {
    NAMED_COLORS.binary_search(&name).is_ok()
}
