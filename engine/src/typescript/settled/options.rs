//! Prettier's options as the formatter's own.
use oxc_formatter::{
    ArrowParentheses, JsFormatOptions, ObjectWrap as Wrap, QuoteProperties, QuoteStyle, Semicolons, TrailingCommas,
};
use oxc_formatter_core::{IndentStyle, IndentWidth, LineEnding, LineWidth};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    arrow_parens: ArrowParens,
    bracket_same_line: bool,
    bracket_spacing: bool,
    #[serde(rename = "embeddedLanguageFormatting")]
    _embedded: Embedded,
    end_of_line: EndOfLine,
    jsx_single_quote: bool,
    object_wrap: ObjectWrap,
    print_width: u16,
    quote_props: QuoteProps,
    semi: bool,
    single_attribute_per_line: bool,
    single_quote: bool,
    tab_width: u8,
    trailing_comma: TrailingComma,
    use_tabs: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ArrowParens {
    Always,
    Avoid,
}

/// Has no effect here: a script with a template in another language is never settled.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Embedded {
    Auto,
    Off,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum EndOfLine {
    Lf,
    Crlf,
    Cr,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ObjectWrap {
    Preserve,
    Collapse,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum QuoteProps {
    AsNeeded,
    Consistent,
    Preserve,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum TrailingComma {
    All,
    Es5,
    None,
}

/// What of the options changes the layout of data files: the line width, the quotes of YAML, and whether the others
/// are the defaults.
pub struct DataLayout {
    pub width: usize,
    pub single_quote: bool,
    pub is_plain: bool,
}

fn quotes(is_single: bool) -> QuoteStyle {
    if is_single {
        QuoteStyle::Single
    } else {
        QuoteStyle::Double
    }
}

impl Options {
    /// Nothing when an option or a value is not one that the formatter has.
    pub fn read(json: &str) -> Option<(JsFormatOptions, DataLayout)> {
        let options = serde_json::from_str::<Options>(json).ok()?;
        if options.tab_width == 0 {
            return None;
        }
        Some((options.for_formatter()?, options.for_data()))
    }

    fn for_data(&self) -> DataLayout {
        DataLayout {
            width: usize::from(self.print_width),
            single_quote: self.single_quote,
            is_plain: self.bracket_spacing
                && matches!(self.end_of_line, EndOfLine::Lf)
                && matches!(self.object_wrap, ObjectWrap::Preserve)
                && self.tab_width == 2
                && !self.use_tabs,
        }
    }

    fn for_formatter(&self) -> Option<JsFormatOptions> {
        Some(JsFormatOptions {
            indent_style: if self.use_tabs {
                IndentStyle::Tab
            } else {
                IndentStyle::Space
            },
            indent_width: IndentWidth::try_from(self.tab_width).ok()?,
            line_ending: match self.end_of_line {
                EndOfLine::Lf => LineEnding::Lf,
                EndOfLine::Crlf => LineEnding::Crlf,
                EndOfLine::Cr => LineEnding::Cr,
            },
            line_width: LineWidth::try_from(self.print_width).ok()?,
            quote_style: quotes(self.single_quote),
            jsx_quote_style: quotes(self.jsx_single_quote),
            quote_properties: match self.quote_props {
                QuoteProps::AsNeeded => QuoteProperties::AsNeeded,
                QuoteProps::Consistent => QuoteProperties::Consistent,
                QuoteProps::Preserve => QuoteProperties::Preserve,
            },
            trailing_commas: match self.trailing_comma {
                TrailingComma::All => TrailingCommas::All,
                TrailingComma::Es5 => TrailingCommas::Es5,
                TrailingComma::None => TrailingCommas::None,
            },
            semicolons: if self.semi {
                Semicolons::Always
            } else {
                Semicolons::AsNeeded
            },
            arrow_parentheses: match self.arrow_parens {
                ArrowParens::Always => ArrowParentheses::Always,
                ArrowParens::Avoid => ArrowParentheses::AsNeeded,
            },
            bracket_spacing: self.bracket_spacing.into(),
            bracket_same_line: self.bracket_same_line,
            single_attribute_per_line: self.single_attribute_per_line,
            object_wrap: match self.object_wrap {
                ObjectWrap::Preserve => Wrap::Preserve,
                ObjectWrap::Collapse => Wrap::Collapse,
            },
            ..JsFormatOptions::default()
        })
    }
}
