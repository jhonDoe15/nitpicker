//! `typeormExistsFix`: rename a TypeORM `findOne`, `findOneBy`, `count` or `countBy` to `exists` or `existsBy`,
//! and rewrite the comparison that tests its result into a test of the boolean.
use super::Existence;
use super::method_of;
use super::tests::{Polarity, count_polarity, negated, null_polarity, placed};
use crate::typescript::rules::Context;
use crate::typescript::rules::query_rows::calls::TYPEORM;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_plain_object, key_name, text_of};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;

#[derive(Clone, Copy)]
struct Target {
    renamed: &'static str,
    counts: bool,
    by_where: bool,
}

#[derive(Clone, Copy)]
struct Applicable<'v> {
    target: Target,
    callee: Node<'v>,
}

const OPTION_KEYS: [&str; 2] = ["where", "withDeleted"];
const WHERE: &str = "where";

fn target_of(method: &str) -> Option<Target> {
    match method {
        "findOne" => Some(Target {
            renamed: "exists",
            counts: false,
            by_where: false,
        }),
        "findOneBy" => Some(Target {
            renamed: "existsBy",
            counts: false,
            by_where: true,
        }),
        "count" => Some(Target {
            renamed: "exists",
            counts: true,
            by_where: false,
        }),
        "countBy" => Some(Target {
            renamed: "existsBy",
            counts: true,
            by_where: true,
        }),
        _ => None,
    }
}

fn owner_index(class: Option<&str>) -> Option<usize> {
    match class? {
        "Repository" => Some(0),
        "EntityManager" => Some(1),
        _ => None,
    }
}

fn options_allowed(options: Option<Node>, target: Target) -> bool {
    if target.by_where {
        return options.is_some_and(|options| !options.is("SpreadElement"));
    }
    let Some(options) = options else { return target.counts };
    if !is_plain_object(Some(options)) {
        return false;
    }
    let keys: Vec<Option<String>> = options.nodes("properties").into_iter().map(key_name).collect();
    keys.iter()
        .all(|key| key.as_deref().is_some_and(|key| OPTION_KEYS.contains(&key)))
        && (target.counts || keys.iter().any(|key| key.as_deref() == Some(WHERE)))
}

fn test_polarity(target: Target, binary: Node, operand: Node) -> Option<Polarity> {
    if target.counts {
        count_polarity(binary, operand)
    } else {
        null_polarity(binary, operand)
    }
}

fn renaming(context: &Context, found: Applicable) -> Option<Edit> {
    let property = found.callee.node("property")?;
    (!has_comment_in(context, property.start(), property.end()))
        .then(|| Edit::replace(property.start(), property.end(), found.target.renamed))
}

fn renamed_text(context: &Context, awaited: Node, found: Applicable) -> Option<String> {
    let property = found.callee.node("property")?;
    let text = context.file.text;
    let before = &text[awaited.start() as usize..property.start() as usize];
    let after = &text[property.end() as usize..awaited.end() as usize];
    Some(format!("{before}{}{after}", found.target.renamed))
}

fn rewritten_test(binary: Node, polarity: Polarity, positive: &str) -> Edit {
    let text = if polarity == Polarity::Present {
        positive.to_string()
    } else {
        negated(positive)
    };
    Edit::replace(binary.start(), binary.end(), placed(binary, &text))
}

fn bound_plan(context: &Context, existence: Existence, found: Applicable) -> Option<Vec<Edit>> {
    let declarator = existence.awaited.parent()?;
    let id = declarator.node("id");
    let bound = declarator.is("VariableDeclarator")
        && id.is_some_and(|id| id.is("Identifier") && id.node("typeAnnotation").is_none())
        && declarator.node("init") == Some(existence.awaited)
        && existence.site.is("Identifier");
    if !bound {
        return None;
    }
    let rename = renaming(context, found);
    let binary = existence.site.parent().filter(|binary| binary.is("BinaryExpression"));
    let Some(binary) = binary else {
        return rename.map(|rename| vec![rename]);
    };
    let polarity = test_polarity(found.target, binary, existence.site)?;
    if has_comment_in(context, binary.start(), binary.end()) {
        return None;
    }
    Some(vec![
        rename?,
        rewritten_test(binary, polarity, text_of(context, existence.site)),
    ])
}

fn inline_plan(context: &Context, existence: Existence, found: Applicable) -> Option<Vec<Edit>> {
    let binary = existence
        .awaited
        .parent()
        .filter(|binary| binary.is("BinaryExpression"));
    let Some(binary) = binary else {
        return renaming(context, found).map(|rename| vec![rename]);
    };
    let polarity = test_polarity(found.target, binary, existence.awaited)?;
    if has_comment_in(context, binary.start(), binary.end()) {
        return None;
    }
    let call = renamed_text(context, existence.awaited, found)?;
    let positive = if polarity == Polarity::Present {
        call
    } else {
        format!("({call})")
    };
    Some(vec![rewritten_test(binary, polarity, &positive)])
}

fn applicable<'v>(types: &RefCell<Types>, call: Node<'v>) -> Option<Applicable<'v>> {
    let (callee, method) = method_of(call)?;
    let target = target_of(&method)?;
    let class = types.borrow_mut().callee_class(call.start(), call.end());
    let index = owner_index(class.as_deref())?;
    if types.borrow_mut().callee_family(call.start(), call.end()) != Some(TYPEORM) {
        return None;
    }
    let receiver = callee.node("object")?;
    if !types
        .borrow_mut()
        .has_property_at(receiver.start(), receiver.end(), target.renamed)
    {
        return None;
    }
    let arguments = call.list("arguments");
    let plain = arguments.len() <= index + 1
        && arguments
            .iter()
            .all(|argument| argument.is_some_and(|argument| !argument.is("SpreadElement")));
    (plain && options_allowed(arguments.get(index).copied().flatten(), target)).then_some(Applicable { target, callee })
}

/// The edits of the `useExists` suggestion, `None` when the call or its test does not fit.
pub fn typeorm_exists(
    context: &Context,
    types: &RefCell<Types>,
    existence: Existence,
    call: Node,
) -> Option<Vec<Edit>> {
    let found = applicable(types, call)?;
    if existence.site == existence.awaited {
        inline_plan(context, existence, found)
    } else {
        bound_plan(context, existence, found)
    }
}
