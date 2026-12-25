use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::eval::Machine;

const BEAN: &str = "org.springframework.context.annotation.Bean";
const ASYNC: &str = "org.springframework.scheduling.annotation.Async";

impl<'a, 't> Machine<'a, 't> {
    fn marked_with(&self, annotations: &[String], wanted: &str) -> bool {
        annotations
            .iter()
            .any(|name| self.with_carried(name.clone()).iter().any(|carried| carried == wanted))
    }

    pub fn declares_bean(&self, node: u32) -> bool {
        let Some(class) = self.class_name(self.node_type(node)) else {
            return false;
        };
        let index = self.resolver.index;
        let mut below: Vec<(&str, usize)> = Vec::new();
        for name in index.lineage(&class).iter().filter(|name| index.from_source(name)) {
            let Some(info) = index.get(name) else { continue };
            for method in &info.methods {
                let key = (method.name.as_str(), method.parameters.len());
                let replaced = below.contains(&key);
                let runs = !method.is_abstract && !method.is_private || *name == class;
                if runs && !replaced && self.marked_with(&method.detail.annotations, BEAN) {
                    return true;
                }
            }
            below.extend(
                info.methods
                    .iter()
                    .map(|method| (method.name.as_str(), method.parameters.len())),
            );
        }
        false
    }

    pub fn runs_async(&self, method: u32) -> bool {
        if self.name(method) != "MethodDeclaration" {
            return false;
        }
        let own = self
            .annotations_on(method)
            .into_iter()
            .flatten()
            .any(|name| name == ASYNC);
        let body = self.parent(method);
        let owner = if body == ROOT { None } else { self.owner_of(body) };
        let Some(class) = owner.and_then(|owner| self.class_name(self.node_type(owner))) else {
            return own;
        };
        let index = self.resolver.index;
        let name = self.text_of(method, "Name").unwrap_or_default();
        own || index
            .lineage(&class)
            .iter()
            .filter_map(|above| index.get(above))
            .any(|info| {
                self.marked_with(&info.class_annotations, ASYNC)
                    || info.methods.iter().any(|above| {
                        *above.name == *name
                            && above.parameters.is_empty()
                            && !above.is_private
                            && !above.is_static
                            && self.marked_with(&above.detail.annotations, ASYNC)
                    })
            })
    }
}
