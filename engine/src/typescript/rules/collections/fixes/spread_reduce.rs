//! `reduceArrayFix` and `reduceObjectFix`: a `reduce` that spreads its accumulator becomes `map`, `flatMap` or
//! `Object.fromEntries` over `map`, when the types prove both build the same value (`fixes/collections/reduce/`).
use super::proofs::{
    has_dense_array_type, has_dense_definite_array_type, has_property, has_single_type, is_primitive_key,
};
use super::reduce::{Facts, Site, expression_text, parenthesized_range};
use crate::typescript::rules::repeated_runs::unwrapped;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::is_declared;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::fixes::copies::starts_from_sized_array;

const FLAT_MAP: &str = "flatMap";

fn is_spread_of(node: Option<Node>, accumulator: Node) -> bool {
    node.is_some_and(|spread| spread.is("SpreadElement") && spread.node("argument") == Some(accumulator))
}

/// `appendedTail`: what `[...accumulator, a, b]` adds.
fn appended_tail<'v>(site: &Site<'v>) -> Option<Vec<Node<'v>>> {
    let elements = site.result.list("elements");
    let (lead, rest) = elements.split_first()?;
    let tail: Vec<Node> = rest.iter().flatten().copied().collect();
    let plain = site.result.is("ArrayExpression") && is_spread_of(*lead, site.accumulator);
    (plain && tail.len() == rest.len() && !tail.is_empty()).then_some(tail)
}

fn is_anonymous_definition(value: Node) -> bool {
    let node = unwrapped(value);
    node.is("ArrowFunctionExpression")
        || ((node.is("FunctionExpression") || node.is("ClassExpression")) && node.node("id").is_none())
}

/// `singleEntry`: the computed entry of `{ ...accumulator, [key]: value }`.
fn single_entry<'v>(site: &Site<'v>) -> Option<Node<'v>> {
    let properties = site.result.list("properties");
    let [lead, Some(entry)] = properties.as_slice() else {
        return None;
    };
    let data = entry.is("Property")
        && entry.text("kind").as_deref() == Some("init")
        && !entry.flag("method")
        && entry.flag("computed")
        && !entry.node("value").is_some_and(is_anonymous_definition);
    (site.result.is("ObjectExpression") && data && is_spread_of(*lead, site.accumulator)).then_some(*entry)
}

impl<'s> Facts<'_, '_, 's> {
    /// `rewriteOf`: the method that gives the same list, and what its callback returns.
    fn rewrite_of(&self, site: &Site, tail: &[Node]) -> Option<(&'static str, String)> {
        if let (Some(first), Some(last), true) = (tail.first(), tail.last(), tail.len() > 1) {
            let start = parenthesized_range(self.context, *first).0;
            let end = parenthesized_range(self.context, *last).1;
            let items = &self.context.file.text[start as usize..end as usize];
            let flat = has_property(self.types, site.receiver, FLAT_MAP);
            return flat.then(|| (FLAT_MAP, format!("[{items}]")));
        }
        let only = *tail.first()?;
        if !only.is("SpreadElement") {
            return Some(("map", expression_text(self.context, only)));
        }
        let items = only.node("argument")?;
        let proven = has_dense_definite_array_type(self.types, items)
            && has_single_type(self.types, items)
            && has_property(self.types, site.receiver, FLAT_MAP);
        proven.then(|| (FLAT_MAP, expression_text(self.context, items)))
    }

    pub fn reduce_array_fix(&self, callback: Node<'s>) -> Option<Edit> {
        let site = self.reduce_site(callback, "ArrayExpression")?;
        let tail = appended_tail(&site)?;
        if starts_from_sized_array(site.receiver) || !has_dense_array_type(self.types, site.receiver) {
            return None;
        }
        let (method, result) = self.rewrite_of(&site, &tail)?;
        let text = self.rewritten_call(&site, method, &site.as_expression_body(result))?;
        Some(Edit::replace(site.call.start(), site.call.end(), text))
    }

    pub fn reduce_object_fix(&self, callback: Node<'s>) -> Option<Edit> {
        let site = self.reduce_site(callback, "ObjectExpression")?;
        let entry = single_entry(&site)?;
        let (key, value) = (entry.node("key")?, entry.node("value")?);
        if is_declared(self.scopes, site.call, "Object")
            || !has_dense_array_type(self.types, site.receiver)
            || !is_primitive_key(self.types, key)
            || !self.types.borrow_mut().global_has_property("Object", "fromEntries")
        {
            return None;
        }
        let pair = format!(
            "[{}, {}]",
            expression_text(self.context, key),
            expression_text(self.context, value)
        );
        let mapped = self.rewritten_call(&site, "map", &pair)?;
        Some(Edit::replace(
            site.call.start(),
            site.call.end(),
            format!("Object.fromEntries({mapped})"),
        ))
    }
}
