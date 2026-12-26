//! `concatReduceFix`: `items.reduce((acc, item) => acc.concat(value), [])` becomes `items.flatMap((item) => value)`,
//! when the types prove both give the same list (`fixes/collections/reduce/`), and the site every such rewrite starts
//! from.
use super::proofs::{has_dense_array_type, has_property, has_single_type, is_plain_concat_argument};
use crate::typescript::rules::Context;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{
    has_comment_in, is_closed_after, text_of, token_char_after, token_char_before,
};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;

const MAX_PARAMETERS: usize = 4;

pub struct Facts<'c, 'a, 's> {
    pub context: &'c Context<'a, 's>,
    pub scopes: &'c Scopes<'a, 's>,
    pub types: &'c RefCell<Types>,
}

/// `ReduceSite`: a `reduce` from an empty seed over a dense array whose callback reads the accumulator once.
pub struct Site<'v> {
    pub call: Node<'v>,
    callee: Node<'v>,
    pub receiver: Node<'v>,
    callback: Node<'v>,
    pub accumulator: Node<'v>,
    pub result: Node<'v>,
    result_range: (u32, u32),
    in_arrow_body: bool,
}

fn is_plain_member(callee: Node, name: &str) -> bool {
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && !callee.flag("optional")
        && callee
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().is_some_and(|found| found == name))
}

fn is_inside_chain(call: Node) -> bool {
    let mut node = call;
    for parent in call.ancestors() {
        if parent.is("ChainExpression") {
            return true;
        }
        let continues = (parent.is("MemberExpression") && parent.node("object") == Some(node))
            || (parent.is("CallExpression") && parent.node("callee") == Some(node))
            || parent.is("TSNonNullExpression");
        if !continues {
            return false;
        }
        node = parent;
    }
    false
}

fn reduce_call_of(callback: Node) -> Option<Node> {
    let call = callback
        .parent()
        .filter(|call| call.is("CallExpression") && call.list("arguments").first() == Some(&Some(callback)))?;
    let plain = call
        .node("callee")
        .is_some_and(|callee| is_plain_member(callee, "reduce"));
    (plain && !call.flag("optional") && call.node("typeArguments").is_none() && !is_inside_chain(call)).then_some(call)
}

/// `soleReturnedValue`: the expression body, or the argument of a body that is one `return`.
pub fn sole_returned_value(callback: Node) -> Option<Node> {
    let body = callback.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    let statements = body.list("body");
    let [Some(only)] = statements.as_slice() else {
        return None;
    };
    only.is("ReturnStatement").then(|| only.node("argument")).flatten()
}

fn nearest_non_arrow_function(node: Node) -> Option<Node> {
    node.ancestors()
        .find(|ancestor| is_function(*ancestor) && !ancestor.is("ArrowFunctionExpression"))
}

fn has_own_arguments(scopes: &Scopes, callback: Node) -> bool {
    let body = callback.node("body");
    let in_body = |found: Node| body.is_some_and(|body| body.contains(found));
    callback.is("FunctionExpression")
        && scopes
            .through("arguments")
            .into_iter()
            .any(|found| in_body(found) && nearest_non_arrow_function(found) == Some(callback))
}

fn is_plain_callback(scopes: &Scopes, callback: Node) -> bool {
    let parameters = callback.list("params");
    let Some(Some(first)) = parameters.first() else {
        return false;
    };
    !callback.flag("async")
        && !callback.flag("generator")
        && callback.node("typeParameters").is_none()
        && callback.node("returnType").is_none()
        && (2..=MAX_PARAMETERS).contains(&parameters.len())
        && first.is("Identifier")
        && first.node("typeAnnotation").is_none()
        && !first.flag("optional")
        && parameters
            .iter()
            .skip(1)
            .all(|parameter| parameter.is_some_and(|parameter| !parameter.is("RestElement")))
        && !has_own_arguments(scopes, callback)
}

pub fn parenthesized_range(context: &Context, node: Node) -> (u32, u32) {
    let mut range = (node.start(), node.end());
    while let (Some((open, '(')), Some((close, ')'))) =
        (token_char_before(context, range.0), token_char_after(context, range.1))
    {
        range = (open, close + 1);
    }
    range
}

/// `expressionText`: a sequence keeps parentheses around it.
pub fn expression_text(context: &Context, node: Node) -> String {
    let text = text_of(context, node);
    if node.is("SequenceExpression") {
        format!("({text})")
    } else {
        text.to_string()
    }
}

impl Site<'_> {
    /// `asExpressionBody`: an object literal keeps parentheses as the body of an arrow function.
    pub fn as_expression_body(&self, text: String) -> String {
        if self.in_arrow_body && text.starts_with('{') {
            format!("({text})")
        } else {
            text
        }
    }
}

fn is_empty_seed(seed: Node, kind: &str) -> bool {
    let items = if kind == "ArrayExpression" {
        "elements"
    } else {
        "properties"
    };
    seed.is(kind) && seed.list(items).is_empty()
}

impl<'s> Facts<'_, '_, 's> {
    /// `reduceSite`, for a seed that is an empty `ArrayExpression` or `ObjectExpression`.
    pub fn reduce_site(&self, callback: Node<'s>, seed_kind: &str) -> Option<Site<'s>> {
        let call = reduce_call_of(callback)?;
        let callee = call.node("callee")?;
        let accumulator = callback.list("params").first().copied().flatten()?;
        let symbol = self.scopes.variable_named(accumulator)?;
        let result = sole_returned_value(callback)?;
        let arguments = call.list("arguments");
        let seed = arguments.get(1).copied().flatten();
        let empty_seed = seed.is_some_and(|seed| is_empty_seed(seed, seed_kind));
        let receiver = callee.node("object")?;
        let references = self.scopes.references(symbol);
        let [reference] = references.as_slice() else {
            return None;
        };
        if arguments.len() != 2
            || !empty_seed
            || is_closed_after(self.context, callee)
            || !is_plain_callback(self.scopes, callback)
            || has_comment_in(self.context, call.start(), call.end())
        {
            return None;
        }
        let in_arrow_body = callback.node("body") == Some(result);
        let result_range = if in_arrow_body {
            parenthesized_range(self.context, result)
        } else {
            (result.start(), result.end())
        };
        Some(Site {
            call,
            callee,
            receiver,
            callback,
            accumulator: reference.identifier,
            result,
            result_range,
            in_arrow_body,
        })
    }

    /// The fix of a `concat` onto the accumulator of the `reduce` whose callback is `callback`.
    pub fn concat_reduce_fix(&self, callback: Node<'s>) -> Option<Edit> {
        let site = self.reduce_site(callback, "ArrayExpression")?;
        let result = site.result;
        let callee = result
            .node("callee")
            .filter(|callee| result.is("CallExpression") && is_plain_member(*callee, "concat"))?;
        let arguments = result.list("arguments");
        let [Some(argument)] = arguments.as_slice() else {
            return None;
        };
        let only_concat = !result.flag("optional")
            && result.node("typeArguments").is_none()
            && callee.node("object") == Some(site.accumulator)
            && !argument.is("SpreadElement");
        if !only_concat
            || !has_dense_array_type(self.types, site.receiver)
            || !has_single_type(self.types, *argument)
            || !is_plain_concat_argument(self.types, *argument)
            || !has_property(self.types, site.receiver, "flatMap")
        {
            return None;
        }
        let text = site.as_expression_body(expression_text(self.context, *argument));
        Some(Edit::replace(
            site.call.start(),
            site.call.end(),
            self.rewritten_call(&site, "flatMap", &text)?,
        ))
    }

    /// `rewrittenCall`: the call of `method` instead of `reduce`, without the accumulator and its seed.
    pub fn rewritten_call(&self, site: &Site, method: &str, result: &str) -> Option<String> {
        let source = self.context.file.text;
        let parameters = site.callback.list("params");
        let (first, next) = (
            parameters.first().copied().flatten()?,
            parameters.get(1).copied().flatten()?,
        );
        let (start, end) = (site.callback.start() as usize, site.callback.end() as usize);
        let (result_start, result_end) = (site.result_range.0 as usize, site.result_range.1 as usize);
        let body = format!(
            "{}{}{}{}",
            &source[start..first.start() as usize],
            &source[next.start() as usize..result_start],
            result,
            &source[result_end..end]
        );
        let property = site.callee.node("property")?;
        Some(format!(
            "{}{method}({body})",
            &source[site.call.start() as usize..property.start() as usize]
        ))
    }
}
