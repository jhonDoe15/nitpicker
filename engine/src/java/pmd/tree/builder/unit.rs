//! A whole source file: its package, its imports and what it declares.
use super::declarations::{Owner, Place, TYPE_DECLARATIONS};
use super::{Builder, find, flag, is_code, range, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use crate::java::pmd::tree::ROOT;
use tree_sitter::Node;

fn dotted_name(declaration: Node<'_>) -> impl DoubleEndedIterator<Item = Node<'_>> {
    code_children(declaration)
        .into_iter()
        .filter(|part| matches!(part.kind(), "identifier" | "scoped_identifier"))
}

impl<'t> Builder<'_, 't> {
    pub fn unit(&mut self, root: Node<'t>) {
        let all = code_children(root);
        self.compact = all.iter().any(|kid| {
            matches!(
                kid.kind(),
                "method_declaration" | "local_variable_declaration" | "field_declaration"
            )
        });
        let start = all.first().map_or(0, Node::start_byte);
        let id = self.open(ROOT, "CompilationUnit", Some(root), start, self.file.text.len());
        self.set(id, "PackageName", text(""));
        let mut implicit = None;
        for part in children(root) {
            self.unit_part(id, part, &mut implicit);
        }
        if let Some(body) = implicit {
            self.set_size(body);
        }
        self.set(id, "Compact", flag(self.compact));
    }

    /// A declaration of the file; `implicit` is the body of the class around the members of a compact source file.
    fn unit_part(&mut self, unit: u32, node: Node<'t>, implicit: &mut Option<u32>) {
        match node.kind() {
            ";" => {
                self.at(implicit.unwrap_or(unit), "EmptyDeclaration", node);
            }
            "package_declaration" => self.package(unit, node),
            "import_declaration" => self.import(unit, node),
            "module_import_declaration" => self.module_import(unit, node),
            kind if TYPE_DECLARATIONS.contains(&kind) && implicit.is_none() => {
                self.type_declaration(unit, node, Place::Top);
            }
            _ if self.compact && is_code(node) => {
                let body = *implicit.get_or_insert_with(|| self.implicit_class(unit, node.start_byte()));
                self.member(body, node, Owner::Class);
                self.static_block(body, node);
            }
            _ => {}
        }
    }

    fn package(&mut self, unit: u32, node: Node<'t>) {
        let id = self.at(unit, "PackageDeclaration", node);
        let name = dotted_name(node).next_back();
        self.node(id).report = name.map(range);
        let package = name.map_or_default(|name| self.joined(name));
        self.set(id, "Name", text(&package));
        self.set(unit, "PackageName", text(&package));
        self.package_modifiers(id, node);
    }

    /// PMD's rules leave a file with such an import to PMD; custom rules see its name.
    fn module_import(&mut self, unit: u32, node: Node<'t>) {
        let id = self.at(unit, "ImportDeclaration", node);
        let name = dotted_name(node).next().map_or_default(|name| self.joined(name));
        self.set(id, "Static", flag(false));
        self.set(id, "ImportOnDemand", flag(false));
        self.set(id, "ImportedName", text(&name));
        self.set(id, "PackageName", text(""));
    }

    fn import(&mut self, unit: u32, node: Node<'t>) {
        let id = self.at(unit, "ImportDeclaration", node);
        let name = dotted_name(node).next().map_or_default(|name| self.joined(name));
        let (package, simple) = name.rsplit_once('.').unwrap_or(("", &name));
        let is_wide = find(node, "asterisk").is_some();
        self.set(id, "Static", flag(find(node, "static").is_some()));
        self.set(id, "ImportOnDemand", flag(is_wide));
        self.set(id, "ImportedName", text(&name));
        if !is_wide {
            self.set(id, "ImportedSimpleName", text(simple));
        }
        self.set(id, "PackageName", text(if is_wide { &name } else { package }));
    }

    /// A top-level `static { }` of a compact source file, which tree-sitter reads as a stray `static` and a block:
    /// PMD reads a static initializer that starts at `static`.
    fn static_block(&mut self, body: u32, block: Node<'t>) {
        let mut keyword = block.prev_sibling();
        while let Some(comment) = keyword.filter(|before| before.kind().ends_with("comment")) {
            keyword = comment.prev_sibling();
        }
        let keyword = keyword.filter(|before| before.kind() == "ERROR" && self.text(*before) == "static");
        let Some(keyword) = keyword.filter(|_| block.kind() == "block") else {
            return;
        };
        let Some(&initializer) = self.node(body).children.last() else {
            return;
        };
        if self.node(initializer).name == "Initializer" {
            self.set(initializer, "Static", flag(true));
            self.node(initializer).start = keyword.start_byte();
        }
    }

    /// The class around the members of a compact source file (JEP 512), which has no name.
    fn implicit_class(&mut self, unit: u32, start: usize) -> u32 {
        const EMPTY: &[&str] = &["SimpleName", "CanonicalName", "BinaryName", "PackageName"];
        const FALSE: &[&str] = &[
            "Abstract",
            "Annotation",
            "Anonymous",
            "Enum",
            "Final",
            "Interface",
            "Local",
            "Nested",
            "Record",
            "RegularClass",
            "RegularInterface",
            "Static",
        ];
        let end = self.file.text.len();
        let id = self.open(unit, "ImplicitClassDeclaration", None, start, end);
        self.modifier_list(id, start, &[]);
        for key in EMPTY {
            self.set(id, key, text(""));
        }
        self.set(id, "Visibility", text("package"));
        for key in FALSE {
            self.set(id, key, flag(false));
        }
        self.set_flags(id, &[("TopLevel", true), ("UnnamedToplevelClass", true)]);
        self.open(id, "ClassBody", None, start, end)
    }
}
