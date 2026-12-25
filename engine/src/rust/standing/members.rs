use super::declared;
use super::words::{Meaning, Reader, Word};
use crate::engine::source::{ancestor, parent};
use crate::rust::crates::{Site, folded, normal};
use tree_sitter::Node;

const AROUND: &[&str] = &["impl_item", "trait_item", "mod_item"];

impl<'f> Reader<'f> {
    pub fn method(&self, member: Node<'f>) -> Option<Word> {
        let receiver = member.child_by_field_name("value")?;
        let called = parent(member)?.child_by_field_name("function") == Some(member);
        if !called || receiver.kind() != "self" {
            return None;
        }
        let name = self.file.text_of(member.child_by_field_name("field")?);
        Some(Word {
            spelled: name.to_string(),
            meaning: self.member(member, name)?,
        })
    }

    pub fn called(&self, name: Node<'f>) -> Option<Word> {
        let member = parent(name).filter(|_| name.kind() == "field_identifier")?;
        self.method(member).filter(|_| member.kind() == "field_expression")
    }

    pub fn member(&self, node: Node<'f>, name: &str) -> Option<Meaning> {
        let block = ancestor(node, AROUND).filter(|block| block.kind() == "impl_item")?;
        let (module, within) = self.model.modules_around(block)?;
        let owner = declared::implemented(self.file, block).filter(|_| parent(block) == Some(module))?;
        let file = normal(self.file.path.as_ref());
        let path: String = within.iter().map(|part| format!("::{part}")).collect();
        let id = format!("{}{path}::{owner}::{name}", folded(&file));
        let site = Site {
            file,
            within,
            owner: Some(owner.to_string()),
            name: name.to_string(),
        };
        let known = self.sites.borrow().contains_key(&id);
        if !known && declared::items(self.file, module, &site).is_empty() || self.is_around(node, Some(&site)) {
            return None;
        }
        self.sites.borrow_mut().insert(id.clone(), site);
        Some(Meaning::Item {
            id,
            rest: String::new(),
        })
    }
}
