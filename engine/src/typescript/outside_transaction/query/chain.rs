use oxc_ast::ast::{CallExpression, Expression, TaggedTemplateExpression};

pub struct Link<'a> {
    pub name: &'a str,
    pub call: Option<&'a CallExpression<'a>>,
    pub tagged: Option<&'a TaggedTemplateExpression<'a>>,
    pub end: u32,
}

pub fn chain<'a>(expression: &'a Expression<'a>) -> (&'a Expression<'a>, Vec<Link<'a>>) {
    let mut links: Vec<Link<'a>> = Vec::new();
    let mut at = expression.get_inner_expression();
    let mut call: Option<&'a CallExpression<'a>> = None;
    let mut tagged: Option<&'a TaggedTemplateExpression<'a>> = None;
    loop {
        let (name, end, object) = match at {
            Expression::CallExpression(inner) => {
                if let Some(outer) = call.replace(inner) {
                    links.push(Link {
                        name: "",
                        call: Some(outer),
                        tagged: None,
                        end: inner.span.end,
                    });
                }
                at = inner.callee.get_inner_expression();
                continue;
            }
            Expression::TaggedTemplateExpression(inner) if inner.tag.as_member_expression().is_some() => {
                tagged = Some(inner);
                at = inner.tag.get_inner_expression();
                continue;
            }
            Expression::StaticMemberExpression(member) => {
                (member.property.name.as_str(), member.property.span.end, &member.object)
            }
            Expression::PrivateFieldExpression(member) => {
                (member.field.name.as_str(), member.field.span.end, &member.object)
            }
            Expression::ComputedMemberExpression(member) => ("[]", member.span.end, &member.object),
            Expression::AwaitExpression(waited) => {
                at = waited.argument.get_inner_expression();
                continue;
            }
            Expression::ChainExpression(found) => match &found.expression {
                oxc_ast::ast::ChainElement::CallExpression(inner) => {
                    call = Some(inner);
                    at = inner.callee.get_inner_expression();
                    continue;
                }
                other => match other.as_member_expression() {
                    Some(member) => {
                        let name = member
                            .static_property_name()
                            .and_then(|name| name.as_str())
                            .unwrap_or("[]");
                        (name, found.span.end, member.object())
                    }
                    None => break,
                },
            },
            _ => break,
        };
        links.push(Link {
            name,
            call: call.take(),
            tagged: tagged.take(),
            end,
        });
        at = object.get_inner_expression();
    }
    if let Some(direct) = call {
        links.push(Link {
            name: "",
            call: Some(direct),
            tagged: None,
            end: at.span_end(),
        });
    }
    links.reverse();
    (at, links)
}

trait SpanEnd {
    fn span_end(&self) -> u32;
}

impl SpanEnd for Expression<'_> {
    fn span_end(&self) -> u32 {
        oxc_span::GetSpan::span(self).end
    }
}

pub fn root_of<'a>(expression: &'a Expression<'a>) -> &'a Expression<'a> {
    chain(expression).0
}
