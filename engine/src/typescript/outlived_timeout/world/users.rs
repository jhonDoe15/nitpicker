//! Where the project uses a function.
use super::World;
use super::at::At;
use super::names::Value;
use crate::typescript::outlived_timeout::known::callee::Callee;
use oxc_ast::AstKind;
use std::rc::Rc;

const MAX_MENTIONS: usize = 40;

#[derive(Default)]
pub struct Users<'w> {
    pub calls: Vec<At<'w>>,
    /// It is also used in a way that does not show who gets its result.
    pub has_others: bool,
}

impl<'w> World<'w> {
    /// The names that code calls a function by.
    pub fn names_of(&self, function: At<'w>) -> Vec<String> {
        let own = match function.kind() {
            AstKind::Function(it) => it.id.as_ref().map(|id| id.name.to_string()),
            _ => None,
        };
        let above = function.up();
        let held = match above.kind() {
            AstKind::VariableDeclarator(it) => it.id.get_binding_identifier().map(|id| id.name.to_string()),
            AstKind::MethodDefinition(it) => it.key.static_name().map(|key| key.display().to_string()),
            AstKind::PropertyDefinition(it) => it.key.static_name().map(|key| key.display().to_string()),
            AstKind::ObjectProperty(it) => it.key.static_name().map(|key| key.display().to_string()),
            AstKind::AssignmentExpression(it) => above.to(&it.left).member().map(|(_, name)| name.to_string()),
            _ => None,
        };
        let mut names: Vec<String> = own
            .into_iter()
            .chain(held)
            .filter(|name| name != "constructor")
            .collect();
        if matches!(self.exported(function.file, "default"), Some(Value::Code(found)) if found == function) {
            let path = &function.file.path;
            let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned());
            let folder = path
                .parent()
                .and_then(|folder| folder.file_name())
                .map(|name| name.to_string_lossy().into_owned());
            names.extend(if stem.as_deref() == Some("index") { folder } else { stem });
        }
        names
    }

    pub fn users(&self, function: At<'w>) -> Rc<Users<'w>> {
        if let Some(known) = self.users.borrow().get(&function.key()) {
            return known.clone();
        }
        let found = Rc::new(self.found_users(function));
        self.users.borrow_mut().insert(function.key(), found.clone());
        found
    }

    fn found_users(&self, function: At<'w>) -> Users<'w> {
        let mut found = Users::default();
        let names = self.names_of(function);
        let mut files = vec![function.file];
        for name in &names {
            let mentions: Vec<_> = self.index.mentions(name).take(MAX_MENTIONS + 1).collect();
            found.has_others |= mentions.len() > MAX_MENTIONS;
            for path in mentions.into_iter().take(MAX_MENTIONS) {
                if let Some(file) = self
                    .file(path)
                    .filter(|file| files.iter().all(|known| known.number != file.number))
                {
                    files.push(file);
                }
            }
        }
        for file in files {
            for at in self.whole(file).all().filter(|_| self.step(1)) {
                self.note_use(at, function, &names, &mut found);
            }
        }
        found
    }

    fn note_use(&self, at: At<'w>, function: At<'w>, names: &[String], found: &mut Users<'w>) {
        let is_named = |name: &str| names.iter().any(|known| known == name);
        let is_import = |at: At<'w>| {
            let declared = at.name().map(|name| name.declaration().kind());
            matches!(
                declared,
                Some(AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_))
            )
        };
        let is_wanted = match at.member() {
            Some((_, name)) => is_named(name),
            None => at.is_name() && (is_named(at.text()) || is_import(at)),
        };
        if !is_wanted {
            return;
        }
        let above = at.up();
        if above.callee() == Some(at) {
            match self.callee(above) {
                Callee::Own(called) if called == function => found.calls.push(above),
                Callee::Unknown if at.member().is_some() && !at.text().starts_with("console") => {
                    found.has_others = true;
                }
                _ => {}
            }
        } else if !matches!(above.kind(), AstKind::ExportSpecifier(_)) && self.value(at) == Value::Code(function) {
            found.has_others = true;
        }
    }
}
