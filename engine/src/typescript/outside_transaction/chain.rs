use oxc_ast::ast::{CallExpression, ChainElement, ChainExpression, Expression, TaggedTemplateExpression};
use oxc_span::GetSpan;

pub struct Link<'a> {
    pub name: &'a str,
    pub call: Option<&'a CallExpression<'a>>,
    pub tagged: Option<&'a TaggedTemplateExpression<'a>>,
    pub end: u32,
}

impl<'a> Link<'a> {
    fn bare(call: &'a CallExpression<'a>, end: u32) -> Link<'a> {
        Link {
            name: "",
            call: Some(call),
            tagged: None,
            end,
        }
    }
}

struct Chain<'a> {
    links: Vec<Link<'a>>,
    at: &'a Expression<'a>,
    call: Option<&'a CallExpression<'a>>,
    tagged: Option<&'a TaggedTemplateExpression<'a>>,
}

fn accessed<'a>(expression: &'a Expression<'a>) -> Option<(&'a str, u32, &'a Expression<'a>)> {
    match expression {
        Expression::StaticMemberExpression(member) => {
            Some((member.property.name.as_str(), member.property.span.end, &member.object))
        }
        Expression::PrivateFieldExpression(member) => {
            Some((member.field.name.as_str(), member.field.span.end, &member.object))
        }
        Expression::ComputedMemberExpression(member) => Some(("[]", member.span.end, &member.object)),
        _ => None,
    }
}

impl<'a> Chain<'a> {
    fn down(&mut self, expression: &'a Expression<'a>) -> bool {
        self.at = expression.get_inner_expression();
        true
    }

    fn called(&mut self, inner: &'a CallExpression<'a>) -> bool {
        if let Some(outer) = self.call.replace(inner) {
            self.links.push(Link::bare(outer, inner.span.end));
        }
        self.down(&inner.callee)
    }

    fn link(&mut self, name: &'a str, end: u32, object: &'a Expression<'a>) -> bool {
        self.links.push(Link {
            name,
            call: self.call.take(),
            tagged: self.tagged.take(),
            end,
        });
        self.down(object)
    }

    fn optional(&mut self, found: &'a ChainExpression<'a>) -> bool {
        if let ChainElement::CallExpression(inner) = &found.expression {
            self.call = Some(inner);
            return self.down(&inner.callee);
        }
        let Some(member) = found.expression.as_member_expression() else {
            return false;
        };
        let name = member.static_property_name().and_then(oxc_str::JSStr::as_str);
        self.link(name.unwrap_or("[]"), found.span.end, member.object())
    }

    fn step(&mut self) -> bool {
        match self.at {
            Expression::CallExpression(inner) => self.called(inner),
            Expression::TaggedTemplateExpression(inner) if inner.tag.as_member_expression().is_some() => {
                self.tagged = Some(inner);
                self.down(&inner.tag)
            }
            Expression::AwaitExpression(waited) => self.down(&waited.argument),
            Expression::ChainExpression(found) => self.optional(found),
            other => accessed(other).is_some_and(|(name, end, object)| self.link(name, end, object)),
        }
    }
}

pub fn chain<'a>(expression: &'a Expression<'a>) -> (&'a Expression<'a>, Vec<Link<'a>>) {
    let mut chain = Chain {
        links: Vec::new(),
        at: expression.get_inner_expression(),
        call: None,
        tagged: None,
    };
    while chain.step() {}
    if let Some(direct) = chain.call {
        chain.links.push(Link::bare(direct, chain.at.span().end));
    }
    chain.links.reverse();
    (chain.at, chain.links)
}

pub fn root_of<'a>(expression: &'a Expression<'a>) -> &'a Expression<'a> {
    chain(expression).0
}
