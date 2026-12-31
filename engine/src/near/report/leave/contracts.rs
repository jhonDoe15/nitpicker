//! What `equals`, `hashCode` and `toString` of two classes make anyone write.
mod compared;

use super::{Match, is_jvm_file};
use crate::near::findings::Hole;
use crate::near::tree::{Node, Tree};
use crate::near::walk::nodes;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

static CONTRACT_METHOD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+)\.(equals|hashCode|toString)\(").expect("pattern"));
static TYPE_ARGUMENTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<.*>|\?$").expect("pattern"));
static PLAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_]+$").expect("pattern"));

struct Contract<'t> {
    owner: &'t str,
    method: &'t str,
    tree: &'t Tree,
}

pub(super) fn simple_name(qualified: &str) -> String {
    let plain = TYPE_ARGUMENTS.replace_all(qualified, "");
    let start = plain.rfind(['.', '$']).map_or(0, |at| at + 1);
    plain[start..].to_owned()
}

fn value_of(node: &Node) -> &str {
    node.value.as_deref().unwrap_or("")
}

fn names_type(node: &Node, owner: &str) -> bool {
    node.children
        .iter()
        .any(|child| child.is("type") && simple_name(value_of(child)) == owner)
}

fn is_cast(node: Option<&Tree>, owner: &str) -> bool {
    let cast = match node {
        Some(node) if node.is("binary") && node.value_is("?:") => node.children.first(),
        other => other,
    };
    cast.is_some_and(|cast| cast.is("expression") && names_type(cast, owner))
}

fn is_argument_as(owner: &str, holder: &Tree, method: &Tree) -> bool {
    if !holder.is("name") {
        return is_cast(Some(holder), owner);
    }
    holder.is_bound()
        && nodes(method).into_iter().any(|node| {
            node.children
                .iter()
                .any(|child| child.is("name") && child.value == holder.value)
                && (names_type(node, owner) || (node.is("declare") && is_cast(node.children.get(2), owner)))
        })
}

fn own_member<'n>(node: &'n Node, contract: &Contract) -> Option<&'n str> {
    if node.is("member") && node.children.first().is_some_and(|holder| holder.is("this")) {
        return node.value.as_deref();
    }
    let mut parts = value_of(node).split('#');
    let (holder, member) = (parts.next().unwrap_or(""), parts.next()?);
    (node.is("name") && simple_name(holder) == contract.owner).then_some(member)
}

fn argument_member<'n>(node: &'n Node, contract: &Contract) -> Option<&'n str> {
    let holder = node.children.first()?;
    (node.is("member") && is_argument_as(contract.owner, holder, contract.tree))
        .then(|| node.value.as_deref())
        .flatten()
}

fn plain_name(node: &Node) -> Option<&str> {
    let value = node.value.as_deref()?;
    (node.is("name") && node.binding.as_deref() == Some("free") && PLAIN.is_match(value)).then_some(value)
}

fn own_name<'n>(node: &'n Node, contract: &Contract) -> Option<&'n str> {
    own_member(node, contract).or_else(|| plain_name(node))
}

fn is_own_type(node: &Node, contract: &Contract) -> bool {
    let text = node.value.as_deref().or(node.text.as_deref()).unwrap_or("");
    node.is("type") && simple_name(text) == contract.owner
}

fn without_names(node: &Node, names: &[&str]) -> String {
    let text = node.value.as_deref().or(node.text.as_deref()).unwrap_or("");
    names
        .iter()
        .filter(|name| !name.is_empty())
        .fold(text.to_owned(), |text, name| text.replace(name, ""))
}

fn pair_of(left: Option<&str>, right: Option<&str>) -> Option<String> {
    Some(format!("{}|{}", left?, right?))
}

struct Sides<'t> {
    left: Contract<'t>,
    right: Contract<'t>,
    left_names: Vec<&'t str>,
    right_names: Vec<&'t str>,
    own_pairs: HashSet<String>,
    argument_pairs: HashSet<String>,
}

fn names_of<'t>(holes: impl Iterator<Item = &'t Tree>, contract: &Contract<'t>) -> Vec<&'t str> {
    std::iter::once(contract.owner)
        .chain(holes.filter_map(|node| own_member(node, contract)))
        .collect()
}

fn sides_of<'t>(holes: &'t [Hole], left: Contract<'t>, right: Contract<'t>) -> Sides<'t> {
    let own_pairs = holes
        .iter()
        .filter_map(|hole| pair_of(own_name(&hole.left, &left), own_name(&hole.right, &right)))
        .collect();
    let argument_pairs = holes
        .iter()
        .filter_map(|hole| pair_of(argument_member(&hole.left, &left), argument_member(&hole.right, &right)))
        .collect();
    Sides {
        left_names: names_of(holes.iter().map(|hole| &hole.left), &left),
        right_names: names_of(holes.iter().map(|hole| &hole.right), &right),
        left,
        right,
        own_pairs,
        argument_pairs,
    }
}

fn is_name_hole(hole: &Hole, sides: &Sides) -> bool {
    let (a, b) = (&hole.left, &hole.right);
    let (left, right) = (&sides.left, &sides.right);
    let read = pair_of(argument_member(a, left), argument_member(b, right));
    let named = pair_of(own_name(a, left), own_name(b, right));
    if pair_of(own_member(a, left), own_member(b, right)).is_some()
        || (is_own_type(a, left) && is_own_type(b, right))
        || read.is_some_and(|read| sides.own_pairs.contains(&read))
        || named.is_some_and(|named| sides.argument_pairs.contains(&named))
        || compared::same_library_type(a, b)
    {
        return true;
    }
    let is_string = |node: &Node| node.is("literal") && node.literal.as_deref() == Some("string");
    is_string(a) && is_string(b) && without_names(a, &sides.left_names) == without_names(b, &sides.right_names)
}

pub(super) fn is_boilerplate(found: &Match) -> bool {
    let [here, other] = found.pair;
    let [first, second] = if here.side == 0 { [here, other] } else { [other, here] };
    let contract = |side: super::super::Side<'_>| {
        let unit = side.unit;
        let groups = is_jvm_file(&unit.file)
            .then(|| CONTRACT_METHOD.captures(&unit.name))
            .flatten()?;
        let owner = groups.get(1).expect("group").as_str().rsplit('.').next()?;
        Some((owner.to_owned(), groups.get(2).expect("group").as_str().to_owned()))
    };
    let (Some((owner, method)), Some((twin, named))) = (contract(first), contract(second)) else {
        return false;
    };
    if method != named || owner == twin {
        return false;
    }
    let left = Contract {
        owner: &owner,
        method: &method,
        tree: &first.unit.tree,
    };
    let right = Contract {
        owner: &twin,
        method: &named,
        tree: &second.unit.tree,
    };
    let finding = &found.finding;
    if finding.verdict == "parameterizable" {
        if [&left, &right]
            .iter()
            .all(|side| compared::only_treats_fields(side.method, side.tree))
        {
            return true;
        }
        let sides = sides_of(&finding.parameters, left, right);
        return finding.parameters.iter().all(|hole| is_name_hole(hole, &sides));
    }
    finding
        .run
        .is_some_and(|run| compared::only_combines_fields(left.method, left.tree, run[0]))
}
