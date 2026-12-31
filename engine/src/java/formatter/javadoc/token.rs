#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Begin,
    End,
    FooterTag,
    SnippetBegin,
    SnippetEnd,
    ListOpen,
    ListClose,
    ItemOpen,
    ItemClose,
    HeaderOpen,
    HeaderClose,
    ParagraphOpen,
    ParagraphClose,
    Quote,
    PreOpen,
    PreClose,
    CodeOpen,
    CodeClose,
    TableOpen,
    TableClose,
    StripBegin,
    StripEnd,
    Comment,
    LineBreak,
    Space,
    ForcedNewline,
    OptionalBreak,
    Literal,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
}

impl Token {
    pub fn new(kind: Kind, text: &str) -> Self {
        Self {
            kind,
            text: text.to_string(),
        }
    }
}
