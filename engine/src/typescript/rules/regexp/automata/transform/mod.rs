//! refa's `transform` with `Transformers.simplify({ ignoreAmbiguity: true, ignoreOrder: true })`: up to ten passes
//! over the RE AST, each leaving the nodes innermost first and running the transformers of the node's type in the
//! order `simplify` combines them, until a pass changes nothing.
mod analysis;
mod assertions;
pub mod first;
mod passes;
mod util;

use super::Fail;
use super::tree::{Concat, Element, Expression};

pub struct Ctx {
    pub max: u32,
    changed: bool,
}

impl Ctx {
    pub fn signal(&mut self) {
        self.changed = true;
    }
}

const MAX_PASSES: usize = 10;

/// `transform(Transformers.simplify(...), expression)`; `Thrown` where a transformer throws.
pub fn simplify(expression: &mut Expression) -> Result<(), Fail> {
    let mut ctx = Ctx {
        max: first_maximum(&expression.alternatives).unwrap_or(0),
        changed: false,
    };
    for _ in 0..MAX_PASSES {
        ctx.changed = false;
        for concat in &mut expression.alternatives {
            visit_concat(concat, &mut ctx)?;
        }
        let (alternatives, source) = (&mut expression.alternatives, expression.source);
        assertions::unnecessary_expression(alternatives, &mut ctx);
        passes::factor::factor_out(alternatives, source, &mut ctx)?;
        passes::move_up_empty(alternatives, source, &mut ctx);
        passes::inline_parent(alternatives, &mut ctx);
        passes::dead_parent(alternatives, &mut ctx);
        passes::union_characters(alternatives, &mut ctx);
        if !ctx.changed {
            break;
        }
    }
    Ok(())
}

/// `determineMaxCharacter`: the maximum of the first character class met, entering nodes in order.
fn first_maximum(alternatives: &[Concat]) -> Option<u32> {
    alternatives
        .iter()
        .flat_map(|concat| &concat.elements)
        .find_map(|element| match element {
            Element::Class { chars, .. } => Some(chars.max),
            other => other.alternatives().and_then(|inner| first_maximum(inner)),
        })
}

fn visit_concat(concat: &mut Concat, ctx: &mut Ctx) -> Result<(), Fail> {
    for element in &mut concat.elements {
        visit_element(element, ctx)?;
    }
    assertions::unnecessary_concat(&mut concat.elements, ctx);
    assertions::apply(concat, ctx)?;
    passes::sort_assertions(&mut concat.elements, ctx);
    passes::merge::merge_with_quantifier(&mut concat.elements, ctx);
    passes::inline_concat(&mut concat.elements, ctx);
    passes::dead_concat(&mut concat.elements, ctx);
    Ok(())
}

fn visit_element(element: &mut Element, ctx: &mut Ctx) -> Result<(), Fail> {
    let Some(alternatives) = element.alternatives_mut() else {
        return Ok(());
    };
    for concat in alternatives.iter_mut() {
        visit_concat(concat, ctx)?;
    }
    let source = element.source();
    let assertion = matches!(element, Element::Assertion { .. });
    let quantifier = matches!(element, Element::Quantifier { .. });
    if assertion {
        assertions::unnecessary_assertion(element, ctx);
    }
    parent(element, source, ctx, |alternatives, ctx| {
        passes::factor::factor_out(alternatives, source, ctx)
    })?;
    if let Element::Quantifier { lazy, .. } = element
        && *lazy
    {
        *lazy = false;
        ctx.signal();
    }
    parent(element, source, ctx, |alternatives, ctx| {
        passes::move_up_empty(alternatives, source, ctx);
        Ok(())
    })?;
    if quantifier {
        passes::nested_quantifiers(element, ctx);
    }
    if assertion {
        passes::inline_assertion(element, ctx);
    } else {
        parent(element, source, ctx, |alternatives, ctx| {
            passes::inline_parent(alternatives, ctx);
            Ok(())
        })?;
    }
    parent(element, source, ctx, |alternatives, ctx| {
        passes::dead_parent(alternatives, ctx);
        passes::union_characters(alternatives, ctx);
        Ok(())
    })
}

fn parent(
    element: &mut Element,
    _source: super::tree::Span,
    ctx: &mut Ctx,
    run: impl FnOnce(&mut Vec<Concat>, &mut Ctx) -> Result<(), Fail>,
) -> Result<(), Fail> {
    match element.alternatives_mut() {
        Some(alternatives) => run(alternatives, ctx),
        None => Ok(()),
    }
}
