//! The accumulator copies of `no-accumulator-concat` other than `concat`: `Object.assign({}, acc, ...)`,
//! `Array.from(acc)` and the copying array methods, on the accumulator or a `const` alias of it.
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const COPYING_METHODS: [&str; 5] = ["slice", "toSpliced", "toSorted", "toReversed", "with"];

pub struct Copy<'v> {
    pub receiver: Node<'v>,
    pub needs_array: bool,
    pub copy: String,
}

fn aliases_of(reducer: Node, accumulator: &str) -> Vec<String> {
    let mut names = vec![accumulator.to_string()];
    let body = reducer.node("body").filter(|body| body.is("BlockStatement"));
    let statements = body.map_or_default(|body| body.nodes("body"));
    let declarations = statements.into_iter().filter(|statement| {
        statement.is("VariableDeclaration") && statement.text("kind").is_some_and(|kind| kind == "const")
    });
    for declarator in declarations.flat_map(|statement| statement.nodes("declarations")) {
        let (Some(id), Some(init)) = (declarator.node("id"), declarator.node("init")) else {
            continue;
        };
        let held = init.is("Identifier") && init.name().is_some_and(|name| names.iter().any(|known| *known == name));
        if id.is("Identifier") && held {
            names.extend(id.name().map(Cow::into_owned));
        }
    }
    names
}

fn held<'v>(node: Option<Node<'v>>, names: &[String]) -> Option<Node<'v>> {
    node.filter(|node| {
        node.is("Identifier") && node.name().is_some_and(|name| names.iter().any(|known| *known == name))
    })
}

fn plain_member(call: Node) -> Option<(Node, String)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let method = callee.node("property")?.name()?.into_owned();
    Some((callee.node("object")?, method))
}

fn static_copy<'v>(call: Node<'v>, names: &[String]) -> Option<Copy<'v>> {
    let (owner, method) = plain_member(call)?;
    let owner = owner.name().filter(|_| owner.is("Identifier"))?;
    let arguments = call.nodes("arguments");
    match (owner.as_ref(), method.as_str()) {
        ("Object", "assign") => {
            let (target, sources) = arguments.split_first()?;
            let receiver = target
                .is("ObjectExpression")
                .then(|| sources.iter().find_map(|source| held(Some(*source), names)))??;
            Some(Copy {
                receiver,
                needs_array: false,
                copy: "Object.assign({}, ...)".to_string(),
            })
        }
        ("Array", "from") if arguments.len() == 1 => {
            let receiver = held(arguments.first().copied(), names)?;
            Some(Copy {
                receiver,
                needs_array: true,
                copy: "Array.from".to_string(),
            })
        }
        _ => None,
    }
}

fn method_copy<'v>(call: Node<'v>, names: &[String]) -> Option<Copy<'v>> {
    let (object, method) = plain_member(call)?;
    let receiver = held(Some(object), names).filter(|_| COPYING_METHODS.contains(&method.as_str()))?;
    Some(Copy {
        receiver,
        needs_array: true,
        copy: method,
    })
}

pub fn accumulator_copy<'v>(call: Node<'v>, reducer: Node<'v>) -> Option<Copy<'v>> {
    let first = reducer
        .nodes("params")
        .first()
        .copied()
        .filter(|first| first.is("Identifier"))?;
    let names = aliases_of(reducer, &first.name()?);
    static_copy(call, &names).or_else(|| method_copy(call, &names))
}
