use crate::rust::rules::per_item::graph::called;
use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::support::{View, arguments, callee, declaration, outer_function, receiver};

#[derive(Clone)]
pub struct Parameter {
    pub function: String,
    pub at: usize,
}

pub struct Given {
    pub function: String,
    pub written_out: Vec<bool>,
}

fn written_out(view: &View, argument: u32) -> bool {
    match view.kind(argument) {
        "reference_expression" => view
            .field(argument, "value")
            .is_some_and(|value| written_out(view, value)),
        "array_expression" => true,
        "macro_invocation" => view.text(argument).starts_with("vec!["),
        _ => false,
    }
}

pub fn given(view: &View, call: u32) -> Option<Given> {
    let by_path = receiver(view, call).is_none_or(|on| view.text(on) == "self");
    let function = callee(view, call).filter(|_| by_path && called(view, call).is_some())?;
    let written_out = arguments(view, call)
        .into_iter()
        .map(|argument| written_out(view, argument))
        .collect();
    Some(Given {
        function: function.to_string(),
        written_out,
    })
}

pub fn walked_parameter(view: &View, around: u32, call: u32) -> Option<Parameter> {
    let walked = match view.kind(around) {
        "for_expression" => view.field(around, "value"),
        _ => view
            .parent(around)
            .and_then(|list| view.parent(list))
            .and_then(|call| receiver(view, call)),
    }?;
    let base = *chain(view, walked).last()?;
    let held = declaration(view, base, view.text(base)).filter(|held| view.kind(*held) == "parameter")?;
    let function = outer_function(view, call)?;
    let list = view.field(function, "parameters")?;
    let mut parameters = view.children(list).iter().filter(|one| view.kind(**one) == "parameter");
    let at = parameters.position(|one| *one == held)?;
    let name = view.text(view.field(function, "name")?).to_string();
    Some(Parameter { function: name, at })
}
