//! The annotations of a declaration with those they carry, and the class a body belongs to.
use crate::java::pmd::xpath::eval::Machine;

/// How many annotations are followed for one that is written.
const MOST: usize = 16;

impl Machine<'_, '_> {
    /// An annotation's full name with the annotations its type carries, two levels deep.
    fn annotation_names(&self, annotation: u32) -> Vec<String> {
        Self::class_name(self.node_type(annotation)).map_or_else(Vec::new, |name| self.with_carried(name))
    }

    pub fn with_carried(&self, name: String) -> Vec<String> {
        let mut found = vec![name];
        let mut at = 0;
        while at < found.len() && found.len() < MOST {
            let info = self.resolver.index.get(&found[at]);
            let carried = info.map_or(&[][..], |info| &info.class_annotations);
            for meta in carried.iter().filter(|meta| !meta.starts_with("java.lang.annotation.")) {
                if !found.contains(meta) {
                    found.push(meta.clone());
                }
            }
            at += 1;
        }
        found
    }

    pub fn annotations_on(&self, id: u32) -> Vec<Vec<String>> {
        self.declared_annotations(id)
            .into_iter()
            .map(|annotation| self.annotation_names(annotation))
            .collect()
    }

    /// The class, enum or record that a class body belongs to.
    pub fn owner_of(&self, body: u32) -> Option<u32> {
        let kinds = ["ClassDeclaration", "EnumDeclaration", "RecordDeclaration"];
        self.above(body).filter(|owner| kinds.contains(&self.name(*owner)))
    }
}
