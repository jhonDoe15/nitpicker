//! @formatjs/icu-messageformat-parser 3.5.21 (MIT), ported for the eslint-plugin-formatjs rules: `parse` with the
//! options the rules call it with (`requiresOtherClause` and `shouldParseSkeletons` on, no locale). It answers the
//! message tree, or the `message` of the error the JavaScript parser throws: the `ErrorKind` name for a syntax error,
//! or the text a skeleton check throws. Locations are left out: the rules report on source nodes, and only their
//! fixes, which the preset drops, read the locations.
mod skeleton;
#[cfg(test)]
mod tests;

use crate::typescript::strings::is_space;

/// One element of a parsed message, with the fields the rules read.
#[derive(Debug, PartialEq)]
pub enum Element {
    Literal(String),
    Argument(String),
    /// `{name, number}`, `{name, date}` or `{name, time}`, and whether a style or skeleton follows the type.
    Formatted {
        kind: Format,
        name: String,
        styled: bool,
    },
    Select {
        name: String,
        options: Vec<Choice>,
    },
    /// `plural` or `selectordinal`.
    Plural {
        name: String,
        options: Vec<Choice>,
        offset: f64,
    },
    Pound,
    Tag {
        name: String,
        children: Vec<Element>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Number,
    Date,
    Time,
}

/// A selector of a `select` or `plural` argument and its message.
pub type Choice = (String, Vec<Element>);

impl Element {
    /// The argument name of an element that takes a value: every element but a literal and `#` (a tag's name too).
    pub fn name(&self) -> Option<&str> {
        match self {
            Element::Argument(name) | Element::Formatted { name, .. } => Some(name),
            Element::Select { name, .. } | Element::Plural { name, .. } | Element::Tag { name, .. } => Some(name),
            Element::Literal(_) | Element::Pound => None,
        }
    }

    /// The options of a `select` or `plural` argument in the order `Object.values` lists them.
    pub fn choices(&self) -> Vec<&Choice> {
        match self {
            Element::Select { options, .. } | Element::Plural { options, .. } => in_key_order(options),
            _ => Vec::new(),
        }
    }
}

/// `Object.values(options)` order: keys that are array indices first, by value, then the others as written.
fn in_key_order(options: &[Choice]) -> Vec<&Choice> {
    let mut ordered: Vec<&Choice> = options.iter().collect();
    ordered.sort_by_key(|(key, _)| array_index(key).map_or((1, 0), |index| (0, index)));
    ordered
}

fn array_index(key: &str) -> Option<u64> {
    let canonical =
        key == "0" || (!key.starts_with('0') && !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit()));
    canonical
        .then(|| key.parse::<u64>().ok())
        .flatten()
        .filter(|index| *index < u64::from(u32::MAX))
}

/// Unicode `Pattern_White_Space`, which the parser skips between tokens and splits number skeletons on.
fn is_pattern_white_space(character: char) -> bool {
    matches!(
        character,
        '\t'..='\r' | ' ' | '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
    )
}

/// Unicode `White_Space`, which ends an identifier.
fn is_white_space(character: char) -> bool {
    matches!(character, '\t'..='\r' | ' ' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}')
        || matches!(
            character,
            '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        )
}

/// Unicode `Pattern_Syntax`, which ends an identifier too; the set is fixed by the standard.
fn is_pattern_syntax(character: char) -> bool {
    matches!(character, '!'..='/' | ':'..='@' | '['..='^' | '`' | '{'..='~' | '\u{a1}'..='\u{a7}' | '\u{a9}' | '\u{ab}')
        || matches!(
            character,
            '\u{ac}' | '\u{ae}' | '\u{b0}' | '\u{b1}' | '\u{b6}' | '\u{bb}' | '\u{bf}' | '\u{d7}'
        )
        || matches!(character, '\u{f7}' | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{203e}' | '\u{2041}'..='\u{2053}')
        || matches!(character, '\u{2055}'..='\u{205e}' | '\u{2190}'..='\u{245f}' | '\u{2500}'..='\u{2775}')
        || matches!(character, '\u{2794}'..='\u{2bff}' | '\u{2e00}'..='\u{2e7f}' | '\u{3001}'..='\u{3003}')
        || matches!(
            character,
            '\u{3008}'..='\u{3020}' | '\u{3030}' | '\u{fd3e}' | '\u{fd3f}' | '\u{fe45}' | '\u{fe46}'
        )
}

/// `_isPotentialElementNameChar`: a character of a tag name after its first letter.
fn is_tag_name_character(character: char) -> bool {
    matches!(character, '-' | '.' | '0'..='9' | '_' | 'a'..='z' | 'A'..='Z' | '\u{b7}' | '\u{c0}'..='\u{d6}')
        || matches!(character, '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' | '\u{200c}' | '\u{200d}')
        || matches!(character, '\u{203f}' | '\u{2040}' | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}')
        || matches!(character, '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
}

const CLOSING_BRACE: &str = "EXPECT_ARGUMENT_CLOSING_BRACE";
const INVALID_TAG: &str = "INVALID_TAG";
const UNMATCHED_CLOSING_TAG: &str = "UNMATCHED_CLOSING_TAG";
const MALFORMED_ARGUMENT: &str = "MALFORMED_ARGUMENT";
const OFFSET_VALUE: &str = "EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE";

/// The argument a fragment sits in: `#` is the count only inside `plural` and `selectordinal`.
#[derive(Clone, Copy, PartialEq)]
enum Parent {
    Message,
    Select,
    Plural,
}

type Parsed<T> = Result<T, String>;

fn failure<T>(kind: &str) -> Parsed<T> {
    Err(kind.to_string())
}

/// Parses a message as `parse(message, { ignoreTag })` does, or answers the thrown error's message.
pub fn parse(message: &str, ignore_tag: bool) -> Result<Vec<Element>, String> {
    Parser {
        characters: message.chars().collect(),
        at: 0,
        ignore_tag,
    }
    .message(0, Parent::Message, false)
}

struct Parser {
    characters: Vec<char>,
    at: usize,
    ignore_tag: bool,
}

impl Parser {
    fn eof(&self) -> bool {
        self.at >= self.characters.len()
    }

    fn current(&self) -> Option<char> {
        self.characters.get(self.at).copied()
    }

    fn peek(&self) -> Option<char> {
        self.characters.get(self.at + 1).copied()
    }

    fn bump(&mut self) {
        if !self.eof() {
            self.at += 1;
        }
    }

    fn bump_if(&mut self, prefix: &str) -> bool {
        let matches = prefix
            .chars()
            .enumerate()
            .all(|(index, wanted)| self.characters.get(self.at + index) == Some(&wanted));
        if matches {
            self.at += prefix.chars().count();
        }
        matches
    }

    /// Moves onto the next `wanted`, or to the end when there is none.
    fn bump_until(&mut self, wanted: char) -> bool {
        match self.characters[self.at..]
            .iter()
            .position(|character| *character == wanted)
        {
            Some(offset) => {
                self.at += offset;
                true
            }
            None => {
                self.at = self.characters.len();
                false
            }
        }
    }

    fn bump_space(&mut self) {
        while self.current().is_some_and(is_pattern_white_space) {
            self.bump();
        }
    }

    fn since(&self, start: usize) -> String {
        self.characters[start..self.at].iter().collect()
    }

    /// `parseIdentifierIfPossible`: the run of characters that are neither white space nor pattern syntax.
    fn identifier(&mut self) -> String {
        let start = self.at;
        while self
            .current()
            .is_some_and(|character| !is_white_space(character) && !is_pattern_syntax(character))
        {
            self.bump();
        }
        self.since(start)
    }

    fn message(&mut self, nesting: u32, parent: Parent, closing_tag: bool) -> Parsed<Vec<Element>> {
        let mut elements = Vec::new();
        while let Some(character) = self.current() {
            let tags = character == '<' && !self.ignore_tag;
            if character == '{' {
                elements.push(self.argument(nesting, closing_tag)?);
            } else if character == '}' && nesting > 0 {
                break;
            } else if character == '#' && parent == Parent::Plural {
                self.bump();
                elements.push(Element::Pound);
            } else if tags && self.peek() == Some('/') {
                if closing_tag {
                    break;
                }
                return failure(UNMATCHED_CLOSING_TAG);
            } else if tags && self.peek().is_some_and(|next| next.is_ascii_alphabetic()) {
                elements.push(self.tag(nesting, parent)?);
            } else {
                elements.push(self.literal(nesting, parent));
            }
        }
        Ok(elements)
    }

    /// A tag: `<b>...</b>`, or `<br/>`, which stays literal text.
    fn tag(&mut self, nesting: u32, parent: Parent) -> Parsed<Element> {
        self.bump();
        let name = self.tag_name();
        self.bump_space();
        if self.bump_if("/>") {
            return Ok(Element::Literal(format!("<{name}/>")));
        }
        if !self.bump_if(">") {
            return failure(INVALID_TAG);
        }
        let children = self.message(nesting + 1, parent, true)?;
        if !self.bump_if("</") {
            return failure("UNCLOSED_TAG");
        }
        if !self.current().is_some_and(|character| character.is_ascii_alphabetic()) {
            return failure(INVALID_TAG);
        }
        if self.tag_name() != name {
            return failure(UNMATCHED_CLOSING_TAG);
        }
        self.bump_space();
        if !self.bump_if(">") {
            return failure(INVALID_TAG);
        }
        Ok(Element::Tag { name, children })
    }

    fn tag_name(&mut self) -> String {
        let start = self.at;
        self.bump();
        while self.current().is_some_and(is_tag_name_character) {
            self.bump();
        }
        self.since(start)
    }

    fn literal(&mut self, nesting: u32, parent: Parent) -> Element {
        let mut value = String::new();
        loop {
            if let Some(quoted) = self.quoted(parent) {
                value.push_str(&quoted);
            } else if let Some(character) = self.unquoted(nesting, parent).or_else(|| self.left_angle()) {
                value.push(character);
            } else {
                break;
            }
        }
        Element::Literal(value)
    }

    /// ICU 4.8 quoting: an apostrophe starts quoted text only before a character that needs it.
    fn quoted(&mut self, parent: Parent) -> Option<String> {
        if self.current() != Some('\'') {
            return None;
        }
        match self.peek() {
            Some('\'') => {
                self.bump();
                self.bump();
                return Some("'".to_string());
            }
            Some('{' | '<' | '>' | '}') => {}
            Some('#') if parent == Parent::Plural => {}
            _ => return None,
        }
        self.bump();
        let mut text: String = self.current().into_iter().collect();
        self.bump();
        while let Some(character) = self.current() {
            if character == '\'' {
                if self.peek() == Some('\'') {
                    text.push('\'');
                    self.bump();
                } else {
                    self.bump();
                    break;
                }
            } else {
                text.push(character);
            }
            self.bump();
        }
        Some(text)
    }

    fn unquoted(&mut self, nesting: u32, parent: Parent) -> Option<char> {
        let character = self.current()?;
        let stops = character == '<'
            || character == '{'
            || (character == '#' && parent == Parent::Plural)
            || (character == '}' && nesting > 0);
        if stops {
            return None;
        }
        self.bump();
        Some(character)
    }

    fn left_angle(&mut self) -> Option<char> {
        let opens = self
            .peek()
            .is_some_and(|next| next.is_ascii_alphabetic() || next == '/');
        if self.current() == Some('<') && (self.ignore_tag || !opens) {
            self.bump();
            return Some('<');
        }
        None
    }

    fn argument(&mut self, nesting: u32, closing_tag: bool) -> Parsed<Element> {
        self.bump();
        self.bump_space();
        match self.current() {
            None => return failure(CLOSING_BRACE),
            Some('}') => {
                self.bump();
                return failure("EMPTY_ARGUMENT");
            }
            Some(_) => {}
        }
        let name = self.identifier();
        if name.is_empty() {
            return failure(MALFORMED_ARGUMENT);
        }
        self.bump_space();
        match self.current() {
            None => failure(CLOSING_BRACE),
            Some('}') => {
                self.bump();
                Ok(Element::Argument(name))
            }
            Some(',') => {
                self.bump();
                self.bump_space();
                if self.eof() {
                    return failure(CLOSING_BRACE);
                }
                self.argument_options(nesting, closing_tag, name)
            }
            Some(_) => failure(MALFORMED_ARGUMENT),
        }
    }

    fn argument_options(&mut self, nesting: u32, closing_tag: bool, name: String) -> Parsed<Element> {
        match self.identifier().as_str() {
            "" => failure("EXPECT_ARGUMENT_TYPE"),
            "number" => self.formatted(Format::Number, name),
            "date" => self.formatted(Format::Date, name),
            "time" => self.formatted(Format::Time, name),
            "select" => self.choice(nesting, closing_tag, name, Parent::Select),
            "plural" | "selectordinal" => self.choice(nesting, closing_tag, name, Parent::Plural),
            _ => failure("INVALID_ARGUMENT_TYPE"),
        }
    }

    /// `{name, number, style}` and the date and time forms; a `::` style is a skeleton, checked after the brace.
    fn formatted(&mut self, kind: Format, name: String) -> Parsed<Element> {
        self.bump_space();
        let mut style = None;
        if self.bump_if(",") {
            self.bump_space();
            let written = self.simple_style()?;
            let trimmed = written.trim_end_matches(is_space);
            if trimmed.is_empty() {
                return failure("EXPECT_ARGUMENT_STYLE");
            }
            style = Some(trimmed.to_string());
        }
        self.argument_close()?;
        if let Some(skeleton) = style.as_deref().and_then(|written| written.strip_prefix("::")) {
            let skeleton = skeleton.trim_start_matches(is_space);
            if kind == Format::Number {
                skeleton::number(skeleton)?;
            } else if skeleton.is_empty() {
                return failure("EXPECT_DATE_TIME_SKELETON");
            } else {
                skeleton::date_time(skeleton)?;
            }
        }
        Ok(Element::Formatted {
            kind,
            name,
            styled: style.is_some(),
        })
    }

    fn argument_close(&mut self) -> Parsed<()> {
        if self.current() != Some('}') {
            return failure(CLOSING_BRACE);
        }
        self.bump();
        Ok(())
    }

    /// `parseSimpleArgStyleIfPossible`: up to the first `}` outside quotes. A `}` that closes a nested `{` is not
    /// consumed, so it ends the style as well, as in the JavaScript parser.
    fn simple_style(&mut self) -> Parsed<String> {
        let start = self.at;
        let mut nested = 0u32;
        while let Some(character) = self.current() {
            match character {
                '\'' => {
                    self.bump();
                    if !self.bump_until('\'') {
                        return failure("UNCLOSED_QUOTE_IN_ARGUMENT_STYLE");
                    }
                    self.bump();
                }
                '{' => {
                    nested += 1;
                    self.bump();
                }
                '}' if nested > 0 => nested -= 1,
                '}' => break,
                _ => self.bump(),
            }
        }
        Ok(self.since(start))
    }

    /// `{name, select, ...}` and `{name, plural, offset:n ...}`.
    fn choice(&mut self, nesting: u32, closing_tag: bool, name: String, parent: Parent) -> Parsed<Element> {
        self.bump_space();
        if !self.bump_if(",") {
            return failure("EXPECT_SELECT_ARGUMENT_OPTIONS");
        }
        self.bump_space();
        let mut selector = self.identifier();
        let mut offset = 0.0;
        if parent == Parent::Plural && selector == "offset" {
            if !self.bump_if(":") {
                return failure(OFFSET_VALUE);
            }
            self.bump_space();
            offset = self.decimal(OFFSET_VALUE, "INVALID_PLURAL_ARGUMENT_OFFSET_VALUE")?;
            self.bump_space();
            selector = self.identifier();
        }
        let options = self.options(nesting, parent, closing_tag, selector)?;
        self.argument_close()?;
        Ok(match parent {
            Parent::Select => Element::Select { name, options },
            _ => Element::Plural { name, options, offset },
        })
    }

    fn options(&mut self, nesting: u32, parent: Parent, closing_tag: bool, first: String) -> Parsed<Vec<Choice>> {
        let select = parent == Parent::Select;
        let mut options: Vec<Choice> = Vec::new();
        let mut selector = first;
        loop {
            if selector.is_empty() {
                let start = self.at;
                if select || !self.bump_if("=") {
                    break;
                }
                self.decimal("EXPECT_PLURAL_ARGUMENT_SELECTOR", "INVALID_PLURAL_ARGUMENT_SELECTOR")?;
                selector = self.since(start);
            }
            if options.iter().any(|(seen, _)| *seen == selector) {
                return failure(if select {
                    "DUPLICATE_SELECT_ARGUMENT_SELECTOR"
                } else {
                    "DUPLICATE_PLURAL_ARGUMENT_SELECTOR"
                });
            }
            self.bump_space();
            if !self.bump_if("{") {
                return failure(if select {
                    "EXPECT_SELECT_ARGUMENT_SELECTOR_FRAGMENT"
                } else {
                    "EXPECT_PLURAL_ARGUMENT_SELECTOR_FRAGMENT"
                });
            }
            let fragment = self.message(nesting + 1, parent, closing_tag)?;
            self.argument_close()?;
            options.push((selector, fragment));
            self.bump_space();
            selector = self.identifier();
        }
        if options.is_empty() {
            return failure(if select {
                "EXPECT_SELECT_ARGUMENT_SELECTOR"
            } else {
                "EXPECT_PLURAL_ARGUMENT_SELECTOR"
            });
        }
        if !options.iter().any(|(selector, _)| selector == "other") {
            return failure("MISSING_OTHER_CLAUSE");
        }
        Ok(options)
    }

    /// `tryParseDecimalInteger`, with the same double arithmetic and safe-integer check.
    fn decimal(&mut self, expect: &str, invalid: &str) -> Parsed<f64> {
        let sign = if self.bump_if("+") || !self.bump_if("-") {
            1.0
        } else {
            -1.0
        };
        let mut digits = false;
        let mut value = 0.0f64;
        while let Some(digit) = self
            .current()
            .and_then(|character| character.is_ascii_digit().then(|| character.to_digit(10)).flatten())
        {
            digits = true;
            value = value * 10.0 + f64::from(digit);
            self.bump();
        }
        if !digits {
            return failure(expect);
        }
        value *= sign;
        if !(value.is_finite() && value.abs() <= 9_007_199_254_740_991.0) {
            return failure(invalid);
        }
        Ok(value)
    }
}
