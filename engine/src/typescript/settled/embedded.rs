//! Templates that hold CSS, GraphQL, HTML or Markdown. Prettier formats them with its parsers of those languages; the
//! formatter linked here leaves them as they stand. A place counts where Prettier may look at its template, also when
//! that template turns out to be another one.
use formatter_ast::ast::{
    Argument, CallExpression, Comment, Decorator, Expression, JSXAttribute, JSXAttributeName, JSXAttributeValue,
    JSXElement, JSXElementName, Program, TaggedTemplateExpression,
};
use formatter_ast_visit::Visit;
use formatter_ast_visit::walk::{
    walk_call_expression, walk_decorator, walk_jsx_attribute, walk_jsx_element, walk_tagged_template_expression,
};
use regex::Regex;
use std::sync::LazyLock;

const TAGS: [&str; 8] = ["css", "styled", "extend", "gql", "graphql", "html", "md", "markdown"];

/// Comments that name the language of the template behind them.
const COMMENTS: [&str; 2] = ["/* HTML */", "/* GraphQL */"];

/// A text without any of these words has no such place.
static WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"css|style|extend|gql|graphql|html|\bmd\b|markdown|HTML|GraphQL|Component").expect("a pattern")
});

/// Whether a tag names one of the languages: `html`, `css.global`, `styled(Button).attrs(...)`, `Button.extend`.
fn names_language(tag: &Expression) -> bool {
    match tag.get_inner_expression() {
        Expression::Identifier(name) => TAGS.contains(&name.name.as_str()),
        Expression::StaticMemberExpression(member) => {
            TAGS.contains(&member.property.name.as_str()) || names_language(&member.object)
        }
        Expression::ComputedMemberExpression(member) => names_language(&member.object),
        Expression::CallExpression(call) => names_language(&call.callee),
        _ => false,
    }
}

#[derive(Default)]
struct Search {
    found: bool,
}

impl<'a> Visit<'a> for Search {
    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        self.found |= names_language(&tagged.tag);
        walk_tagged_template_expression(self, tagged);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let is_template = |argument: &Argument| matches!(argument, Argument::TemplateLiteral(_));
        self.found |= call.callee.is_specific_id("graphql") && call.arguments.iter().any(is_template);
        walk_call_expression(self, call);
    }

    fn visit_decorator(&mut self, decorator: &Decorator<'a>) {
        let called = match &decorator.expression {
            Expression::CallExpression(call) => &call.callee,
            other => other,
        };
        self.found |= called.is_specific_id("Component");
        walk_decorator(self, decorator);
    }

    fn visit_jsx_attribute(&mut self, attribute: &JSXAttribute<'a>) {
        let is_css = matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "css");
        self.found |= is_css && matches!(attribute.value, Some(JSXAttributeValue::ExpressionContainer(_)));
        walk_jsx_attribute(self, attribute);
    }

    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        let name = &element.opening_element.name;
        self.found |= matches!(name, JSXElementName::Identifier(name) if name.name == "style");
        walk_jsx_element(self, element);
    }
}

/// Whether a template of the script may hold another language.
pub fn has_embedded(text: &str, program: &Program) -> bool {
    if !text.contains('`') || !WORDS.is_match(text) {
        return false;
    }
    let is_mark = |comment: &Comment| {
        let written = &text[comment.span.start as usize..comment.span.end as usize];
        COMMENTS.contains(&written)
    };
    if program.comments.iter().any(is_mark) {
        return true;
    }
    let mut search = Search::default();
    search.visit_program(program);
    search.found
}
