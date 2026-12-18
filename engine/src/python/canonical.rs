use super::Lines;
use ruff_python_ast::{
    Expr, Stmt,
    statement_visitor::{self, StatementVisitor},
    token::{TokenKind, Tokens},
};
use ruff_text_size::{Ranged, TextRange};
use serde_json::{Map, Value, json};

#[derive(Default)]
struct Docstrings(Vec<TextRange>);
impl<'a> StatementVisitor<'a> for Docstrings {
    fn visit_body(&mut self, body: &'a [Stmt]) {
        if let Some(Stmt::Expr(first)) = body.first()
            && matches!(&*first.value, Expr::StringLiteral(_))
        {
            self.0.push(first.range());
        }
        statement_visitor::walk_body(self, body);
    }
}

pub fn functions(body: &[Stmt], text: &str, tokens: &Tokens, lines: &Lines) -> Value {
    let mut functions = Map::new();
    for stmt in body {
        let Stmt::FunctionDef(function) = stmt else { continue };
        let mut docs = Docstrings::default();
        docs.visit_body(&function.body);
        let mut words = Vec::new();
        let mut strings = Vec::new();
        for token in tokens.in_range(function.range()) {
            let kind = token.kind();
            if kind.is_trivia()
                || matches!(
                    kind,
                    TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::EndOfFile
                )
                || docs.0.iter().any(|range| range.contains(token.start()))
            {
                continue;
            }
            let word = &text[token.range()];
            if word == ";" {
                continue;
            }
            if matches!(word, ")" | "]" | "}") && words.last() == Some(&",") {
                words.pop();
            }
            if kind == TokenKind::String {
                strings.push(words.len())
            }
            words.push(word);
        }
        functions.insert(
            lines.line(function.name.start()).to_string(),
            json!({"tokens":words,"strings":strings}),
        );
    }
    Value::Object(functions)
}
