//! How a report names a method and its file. Both are worked out on the first ask: most methods are never reported.
use super::method::MethodFlow;
use crate::java::effects::classes::index::ClassIndex;
use crate::java::effects::classes::store::Loaded;

impl MethodFlow {
    /// The source file the method is reported in; empty when the class file names none.
    pub fn file(&self) -> &str {
        let class = &self.owner.class;
        let file = self.owner.lines().file().or(class.source_file.as_deref());
        file.unwrap_or("")
    }

    /// The method as a report names it: `Type.method`, a body the compiler made by the method it was written in.
    pub fn name(&self) -> &str {
        let shown = || display_name(&self.index, &self.owner, &self.def().name);
        self.name.get_or_init(shown)
    }
}

/// Java's `String.split("\\$")`: no empty strings at the end.
fn dollar_parts(name: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = name.split('$').collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

/// Whether a project class is anonymous: its own entry of the `InnerClasses` attribute has no name.
pub(super) fn anonymous(index: &ClassIndex, kind: &str) -> bool {
    let Some(node) = index.node(kind) else {
        return false;
    };
    let own = node.class.inner_classes.iter().find(|inner| &*inner.name == kind);
    own.is_some_and(|inner| inner.inner_name.is_none())
}

/// The name a report gives a method; see `MethodFlow::name`.
fn display_name(index: &ClassIndex, owner: &Loaded, method: &str) -> String {
    let mut name = method.to_string();
    let mut kind = owner.class.name.to_string();
    let mut node = Some(owner);
    for _ in 0..12 {
        let Some(class) = node
            .map(|loaded| &loaded.class)
            .filter(|class| anonymous(index, &class.name))
        else {
            break;
        };
        name = class.outer_method.as_deref().map_or(name, String::from);
        let enclosing = class
            .name
            .rfind('$')
            .filter(|dollar| *dollar > 0)
            .map_or(&*class.name, |dollar| &class.name[..dollar]);
        kind = class.outer_class.as_deref().unwrap_or(enclosing).to_string();
        node = index.node(&kind).map(|node| &**node);
    }
    if name.starts_with("lambda$") {
        let parts = dollar_parts(&name);
        name = parts.get(1).map_or(name.clone(), std::string::ToString::to_string);
    }
    for marker in ["$lambda", "$default", "$suspendImpl"] {
        if let Some(at) = name.find(marker).filter(|at| *at > 0) {
            name.truncate(at);
        }
    }
    format!(
        "{}.{name}",
        kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".")
    )
}
