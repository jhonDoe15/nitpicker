//! A class file with its code, decoded once for every module view that reads it.
mod lines;
mod named;

use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::effects::frames::{self, Analysis};
use lines::Lines;
use named::Named;
use std::sync::OnceLock;

/// A class with its method bodies, and the facts about it that do not depend on a module's class path.
pub struct Loaded {
    pub class: ClassFile,
    named: OnceLock<Named>,
    lines: OnceLock<Lines>,
    method_lines: Vec<OnceLock<Vec<i32>>>,
    analyses: Vec<OnceLock<Analysis>>,
}

impl Loaded {
    pub fn new(class: ClassFile) -> Loaded {
        let cells = class.methods.len();
        let mut loaded = Loaded {
            class,
            named: OnceLock::new(),
            lines: OnceLock::new(),
            method_lines: Vec::new(),
            analyses: Vec::new(),
        };
        loaded.method_lines.resize_with(cells, OnceLock::new);
        loaded.analyses.resize_with(cells, OnceLock::new);
        loaded
    }

    /// What the code names, worked out once: a view asks it of every class it holds.
    pub fn named(&self) -> &Named {
        self.named.get_or_init(|| Named::of(&self.class))
    }

    pub fn lines(&self) -> &Lines {
        self.lines.get_or_init(|| Lines::of(&self.class))
    }

    pub fn method(&self, method: usize) -> &Method {
        &self.class.methods[method]
    }

    pub fn method_lines(&self, method: usize) -> &[i32] {
        self.method_lines[method].get_or_init(|| self.lines().of_method(self.method(method)))
    }

    pub fn analysis(&self, method: usize) -> &Analysis {
        self.analyses[method].get_or_init(|| frames::analyze(&self.class.name, self.method(method)))
    }
}
