use super::super::eval::names::left_out;
use crate::java::bytecode::class::Method;
use crate::java::effects::classes::annotations;

pub fn says_left_out(method: &Method, position: usize) -> bool {
    let declared = method.parameters.get(position).and_then(|(name, _)| name.as_deref());
    let lists = [
        &method.visible_parameter_annotations,
        &method.invisible_parameter_annotations,
    ];
    let written = lists.iter().filter_map(|list| list.get(position)).flatten();
    let mut texts = written.flat_map(|one| {
        annotations::strings(Some(one), "value")
            .into_iter()
            .chain(annotations::strings(Some(one), "name"))
    });
    declared.is_some_and(left_out) || texts.any(|text| left_out(&text))
}
