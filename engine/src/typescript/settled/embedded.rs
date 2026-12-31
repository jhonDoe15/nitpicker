//! Templates that hold CSS, GraphQL, HTML or Markdown. Prettier formats them with its parsers of those languages; the
//! formatter linked here leaves them as they stand.
use formatter_ast::ast::{Expression, Program, TaggedTemplateExpression};
use formatter_ast_visit::Visit;
use formatter_ast_visit::walk::walk_tagged_template_expression;

const TAGS: [&str; 8] = ["css", "styled", "extend", "gql", "graphql", "html", "md", "markdown"];

/// What marks a template without a tag, spelled as Prettier prints it: a script that spells it in another way is not
/// written as Prettier prints it either.
const MARKS: [&str; 6] = [
    "/* HTML */",
    "/* GraphQL */",
    "graphql(",
    "@Component",
    "css={",
    "<style",
];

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
}

/// Whether a template of the script may hold another language.
pub fn has_embedded(text: &str, program: &Program) -> bool {
    if !text.contains('`') {
        return false;
    }
    let mut search = Search::default();
    search.visit_program(program);
    search.found || MARKS.iter().any(|mark| text.contains(mark))
}
