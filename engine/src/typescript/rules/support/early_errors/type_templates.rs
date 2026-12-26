//! Template literal types without placeholders. The TypeScript scanner reads an escape that is not valid in one as
//! written and reports nothing, so typescript-estree accepts the file; oxc reports the same error it reports for an
//! untagged template in an expression, which typescript-estree refuses.
use oxc_ast::ast::{
    Program, TSLiteral, TSLiteralType, TSTemplateLiteralType, TaggedTemplateExpression, TemplateElement,
    TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};

pub const BAD_ESCAPE: &str = "Bad escape sequence in untagged template literal";

/// Whether every untagged template that oxc read without a cooked text is a literal type with no placeholders.
pub fn only_in_literal_types(program: &Program) -> bool {
    let mut check = Check { elsewhere: false };
    check.visit_program(program);
    !check.elsewhere
}

struct Check {
    elsewhere: bool,
}

fn uncooked(quasis: &[TemplateElement]) -> bool {
    quasis.iter().any(|quasi| quasi.value.cooked.is_none())
}

impl<'a> Visit<'a> for Check {
    fn visit_ts_literal_type(&mut self, literal: &TSLiteralType<'a>) {
        if !matches!(&literal.literal, TSLiteral::TemplateLiteral(template) if template.expressions.is_empty()) {
            walk::walk_ts_literal_type(self, literal);
        }
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        self.elsewhere |= uncooked(&template.quasis);
        walk::walk_template_literal(self, template);
    }

    fn visit_ts_template_literal_type(&mut self, template: &TSTemplateLiteralType<'a>) {
        self.elsewhere |= uncooked(&template.quasis);
        walk::walk_ts_template_literal_type(self, template);
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        self.visit_expression(&tagged.tag);
        if let Some(arguments) = &tagged.type_arguments {
            self.visit_ts_type_parameter_instantiation(arguments);
        }
        for expression in &tagged.quasi.expressions {
            self.visit_expression(expression);
        }
    }
}
