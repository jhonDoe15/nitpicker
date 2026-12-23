use roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;
use std::path::Path;

const DEPTH: usize = 5;

#[derive(Debug, Default, Clone)]
pub(super) struct Statement {
    pub text: String,
    pub conditional: bool,
    pub unresolved: bool,
}

#[derive(Default)]
pub(super) struct Statements(HashMap<(String, String), Vec<Statement>>);

impl Statements {
    pub(super) fn of(&self, namespace: &str, id: &str) -> &[Statement] {
        self.0
            .get(&(namespace.to_string(), id.to_string()))
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn load(roots: &[String]) -> Statements {
        let mut found = Statements::default();
        for root in roots {
            let path = Path::new(root);
            if path.is_dir() {
                let walked = walkdir::WalkDir::new(path)
                    .sort_by_file_name()
                    .into_iter()
                    .filter_map(Result::ok);
                for file in walked.filter(|entry| entry.path().extension().is_some_and(|kind| kind == "xml")) {
                    if let Ok(text) = std::fs::read_to_string(file.path()) {
                        found.read(&text);
                    }
                }
            } else if root.ends_with(".jar") {
                found.read_jar(path);
            }
        }
        found
    }

    fn read_jar(&mut self, path: &Path) {
        let Ok(file) = std::fs::File::open(path) else { return };
        let Ok(mut jar) = zip::ZipArchive::new(file) else {
            return;
        };
        for at in 0..jar.len() {
            let Ok(mut entry) = jar.by_index(at) else { continue };
            let mut text = String::new();
            let xml = entry.name().is_ok_and(|name| name.ends_with(".xml"));
            if xml && std::io::Read::read_to_string(&mut entry, &mut text).is_ok() {
                self.read(&text);
            }
        }
    }

    fn read(&mut self, text: &str) {
        if !text.contains("<mapper") {
            return;
        }
        let options = ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        };
        let Ok(document) = Document::parse_with_options(text, options) else {
            return;
        };
        let mapper = document.root_element();
        let Some(namespace) = mapper.attribute("namespace").filter(|_| mapper.has_tag_name("mapper")) else {
            return;
        };
        let fragments: HashMap<&str, Node<'_, '_>> = mapper
            .children()
            .filter(|node| node.has_tag_name("sql"))
            .filter_map(|node| Some((node.attribute("id")?, node)))
            .collect();
        for node in mapper.children().filter(|node| node.has_tag_name("select")) {
            let Some(id) = node.attribute("id") else { continue };
            let mut statement = Statement::default();
            gather(node, namespace, &fragments, 0, &mut statement);
            self.0
                .entry((namespace.to_string(), id.to_string()))
                .or_default()
                .push(statement);
        }
    }
}

fn gather(node: Node, namespace: &str, fragments: &HashMap<&str, Node>, depth: usize, found: &mut Statement) {
    for child in node.children() {
        if let Some(text) = child.text().filter(|_| child.is_text()) {
            found.text.push_str(text);
            found.text.push(' ');
            continue;
        }
        if !child.is_element() {
            continue;
        }
        let tag = child.tag_name().name();
        if tag == "if" && child.attribute("test") == Some("distinct") {
            continue;
        }
        if tag == "include" {
            let id = child.attribute("refid").unwrap_or_default();
            let local = id
                .strip_prefix(namespace)
                .and_then(|rest| rest.strip_prefix('.'))
                .unwrap_or(id);
            match fragments.get(local).filter(|_| depth < DEPTH) {
                Some(fragment) => gather(*fragment, namespace, fragments, depth + 1, found),
                None => found.unresolved = true,
            }
            continue;
        }
        found.conditional |= matches!(tag, "where" | "if" | "choose" | "foreach");
        for attribute in child.attributes().filter(|_| tag == "trim" || tag == "foreach") {
            found.text.push_str(attribute.value());
            found.text.push(' ');
        }
        gather(child, namespace, fragments, depth, found);
    }
}
