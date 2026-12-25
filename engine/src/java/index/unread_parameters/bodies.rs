use crate::java::bytecode::class::{ClassFile, Method, Options};
use crate::java::bytecode::code::{Code, Operand, opcodes};
use crate::java::index::query::View;
use crate::java::index::summary::Symbol;
use std::collections::HashMap;
use std::path::Path;

const NATIVE: u32 = 0x0100;

#[derive(Clone)]
pub enum Body {
    Missing,
    Written { fixed: Vec<bool>, placeholder: bool },
}

#[derive(Default)]
pub struct Bodies {
    classes: HashMap<Symbol, HashMap<String, Body>>,
}

impl Bodies {
    pub fn of(&mut self, view: &View, method: Symbol) -> Option<Body> {
        let owner = view.type_around(method)?;
        let class = self.classes.entry(owner.name).or_insert_with(|| {
            let file = owner
                .folder
                .join(format!("{}.class", view.index.names.text(owner.name)));
            read(&file).unwrap_or_default()
        });
        let (_, signature) = view.index.names.text(method).split_once('#')?;
        class.get(signature).cloned()
    }
}

fn read(file: &Path) -> Option<HashMap<String, Body>> {
    let bytes = std::fs::read(file).ok()?;
    let class = ClassFile::read(
        &bytes,
        Options {
            skip_frames: true,
            ..Options::default()
        },
    )
    .ok()?;
    let known = class.methods.iter().filter(|method| method.access & NATIVE == 0);
    Some(
        known
            .map(|method| (format!("{}{}", method.name, method.desc), body(method)))
            .collect(),
    )
}

fn body(method: &Method) -> Body {
    let Some(code) = &method.code else { return Body::Missing };
    let annotated = |at: usize| {
        let lists = [
            &method.visible_parameter_annotations,
            &method.invisible_parameter_annotations,
        ];
        lists
            .iter()
            .any(|list| list.get(at).is_some_and(|found| !found.is_empty()))
    };
    let read = |slot: u16| {
        code.nodes
            .iter()
            .filter_map(|node| node.insn())
            .any(|insn| match insn.operand {
                Operand::Var(var) => var == slot && (opcodes::ILOAD..=opcodes::ALOAD).contains(&insn.opcode),
                Operand::Iinc { var, .. } => var == slot,
                _ => false,
            })
    };
    let slots = slots(&method.desc).into_iter().enumerate();
    let fixed = slots.map(|(at, slot)| annotated(at) || read(slot)).collect();
    Body::Written {
        fixed,
        placeholder: is_placeholder(code),
    }
}

fn is_placeholder(code: &Code) -> bool {
    let mut insns = code.nodes.iter().filter_map(|node| node.insn()).map(|insn| insn.opcode);
    let returns = |opcode: u8| (opcodes::IRETURN..=opcodes::RETURN).contains(&opcode);
    let first = insns.clone().next();
    first == Some(opcodes::RETURN) || !insns.any(returns)
}

fn slots(descriptor: &str) -> Vec<u16> {
    let (mut found, mut slot) = (Vec::new(), 1);
    let mut rest = descriptor.trim_start_matches('(');
    while !rest.starts_with(')') && !rest.is_empty() {
        let element = rest.trim_start_matches('[');
        let is_wide = element.len() == rest.len() && element.starts_with(['J', 'D']);
        found.push(slot);
        slot += if is_wide { 2 } else { 1 };
        let length = if element.starts_with('L') {
            element.find(';').map_or(element.len(), |end| end + 1)
        } else {
            1
        };
        rest = &element[length..];
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_two_slots_for_a_long_and_a_double() {
        assert_eq!(slots("(JLjava/lang/String;[JDI)V"), [1, 3, 4, 5, 7]);
        assert_eq!(slots("()V"), Vec::<u16>::new());
    }
}
