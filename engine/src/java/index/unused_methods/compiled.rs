use crate::java::bytecode::class::{ClassFile, Options};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::pool::Const;
use crate::java::index::query::View;
use crate::java::index::summary::declaring;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const INITIALIZER: &str = "<init>";
const UNNAMED: &str = "";

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Place {
    pub owner: String,
    pub method: String,
}

pub struct Called {
    pub name: String,
    pub parameters: usize,
    pub takes_more: bool,
}

impl Called {
    pub fn takes(&self, arguments: usize) -> bool {
        self.parameters == arguments || (self.takes_more && arguments + 1 >= self.parameters)
    }

    fn of(name: &str, descriptor: &str) -> Called {
        let parameters =
            super::signature::simple_types(descriptor.split(')').next().unwrap_or_default().trim_start_matches('('));
        let takes_more = parameters.last().is_some_and(|last| last.ends_with("[]"));
        Called {
            name: name.to_string(),
            parameters: parameters.len(),
            takes_more,
        }
    }
}

pub type CompiledCalls = HashMap<Place, Vec<Called>>;

pub fn classes_by_source(view: &View) -> HashMap<PathBuf, Vec<PathBuf>> {
    let mut found: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for class in view.index.modules.values().flat_map(|module| &module.types) {
        if let Some(source) = &class.source {
            let file = class
                .folder
                .join(format!("{}.class", view.index.names.text(class.name)));
            found.entry(source.clone()).or_default().push(file);
        }
    }
    found
}

pub fn compiled_calls(classes: &[PathBuf]) -> Option<CompiledCalls> {
    let mut found = CompiledCalls::new();
    for class in classes {
        read(class, &mut found)?;
    }
    Some(found)
}

fn read(file: &Path, found: &mut CompiledCalls) -> Option<()> {
    let bytes = std::fs::read(file).ok()?;
    let class = ClassFile::read(
        &bytes,
        Options {
            skip_frames: true,
            ..Options::default()
        },
    )
    .ok()?;
    let is_unnamed = class
        .name
        .split('$')
        .skip(1)
        .any(|part| part.starts_with(|letter: char| letter.is_ascii_digit()));
    let owner = if is_unnamed { UNNAMED } else { &class.name };
    for method in &class.methods {
        let Some(code) = &method.code else { continue };
        let calls = found
            .entry(Place {
                owner: owner.to_string(),
                method: declared_in(&method.name).to_string(),
            })
            .or_default();
        let instructions = code.nodes.iter().filter_map(|node| node.insn());
        calls.extend(instructions.flat_map(|insn| called(&insn.operand)));
    }
    Some(())
}

/// The method an instruction calls, or those a dynamic call is handed.
fn called(operand: &Operand) -> Vec<Called> {
    let handles = |argument: &Const| match argument {
        Const::Handle(handle) => Some(Called::of(&handle.member.name, &handle.member.desc)),
        _ => None,
    };
    match operand {
        Operand::Method(member) => vec![Called::of(&member.name, &member.desc)],
        Operand::Dynamic(call) => call.arguments.iter().filter_map(handles).collect(),
        _ => Vec::new(),
    }
}

fn declared_in(method: &str) -> &str {
    match declaring(method) {
        "<clinit>" => INITIALIZER,
        name => name,
    }
}
