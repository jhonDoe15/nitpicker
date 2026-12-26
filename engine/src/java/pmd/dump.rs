//! Writes the PMD-shaped tree of every file as text, to compare it with a dump made by PMD itself.
use super::tree::{PmdTree, ROOT, Value};
use super::xpath::eval::Machine;
use super::xpath::library::CallFacts;
use crate::engine::source::SourceFile;
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::Resolver;
use std::fmt::Write;

pub struct TreeDump;

fn shown(value: &Value) -> String {
    match value {
        Value::Text(text) => text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r"),
        Value::Flag(flag) => flag.to_string(),
        Value::Whole(whole) => whole.to_string(),
        Value::Real(real) => super::tree::text::java_double(*real),
        Value::List(items) => format!("[{}]", items.join(", ")),
    }
}

fn type_text(kind: &Type) -> String {
    match kind {
        Type::Null => "?null".to_string(),
        Type::Array(element) => format!("{}[]", type_text(element)),
        other => other.erased().name().split('&').next().unwrap_or_default().to_string(),
    }
}

fn call_text(call: &CallFacts) -> String {
    let formals: Vec<String> = call.formals.iter().map(type_text).collect();
    let sign = if call.exact { "=" } else { "<" };
    let formals = formals.join(",");
    format!("{}{sign}{}({formals})", type_text(&call.qualifier), call.name)
}

struct Dump<'d, 'a, 't> {
    machine: &'d Machine<'a, 't>,
    /// Whether to write the types the engine gives nodes and calls too.
    typed: bool,
    out: String,
}

impl Dump<'_, '_, '_> {
    fn node(&mut self, id: u32, depth: usize) {
        let tree = self.machine.tree;
        let node = &tree.nodes[id as usize];
        let mut names = tree.attribute_names(id);
        names.sort_unstable();
        names.dedup();
        let _ = write!(self.out, "{}{}", " ".repeat(depth), node.name);
        for name in names {
            if let Some(value) = tree.attribute(self.machine.file, id, name) {
                let _ = write!(self.out, " {name}={}\u{1}", shown(&value));
            }
        }
        if self.typed {
            self.types(id);
        }
        self.out.push('\n');
        for kid in &node.children {
            self.node(*kid, depth + 1);
        }
    }

    fn types(&mut self, id: u32) {
        if matches!(
            self.machine.tree.nodes[id as usize].name,
            "MethodCall" | "ConstructorCall"
        ) {
            let call = self.machine.call_facts(id);
            let written = call.map_or("!".to_string(), |call| call_text(&call));
            let _ = write!(self.out, " Sig={written}\u{1}");
        }
        if let Some(kind) = self.machine.node_type(id) {
            let _ = write!(self.out, " Ty={}\u{1}", type_text(&kind));
        }
    }
}

impl FileRule for TreeDump {
    fn id(&self) -> &'static str {
        "_PmdTree"
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, _out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        let scope = &crate::java::types::scope::FileScope::of(file);
        let Some(target) = crate::engine::settings::debug_value("tree-out") else {
            return;
        };
        if crate::engine::settings::debugging("tree-sexp") {
            eprintln!("{}", file.tree.root_node().to_sexp());
        }
        let resolver = Resolver::new(&project.index, file, scope);
        let tree = PmdTree::build(file, file.tree.root_node(), &resolver);
        let machine = Machine::new(&tree, file, &resolver);
        let typed = crate::engine::settings::debugging("tree-types");
        let mut dump = Dump {
            machine: &machine,
            typed,
            out: String::new(),
        };
        for (id, node) in tree.nodes.iter().enumerate() {
            if node.parent == ROOT {
                dump.node(id as u32, 0);
            }
        }
        let name = format!("{}.txt", file.path.replace('/', "_"));
        let _ = std::fs::write(std::path::Path::new(&target).join(name), dump.out);
    }
}
