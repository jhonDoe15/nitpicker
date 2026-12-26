//! The other files of the project that a declaration is followed into, such as the file of a DTO class: each is
//! parsed once and kept for as long as the file that asks for it is linted.
use super::{Parens, parens_of};
use crate::typescript::resolve::with_side_parsed;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::typed::offsets::Utf16;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::tables::kind;
use oxc_semantic::SemanticBuilder;
use std::cell::OnceCell;

const DECLARATIONS: [u32; 3] = [
    kind::CLASS_DECLARATION,
    kind::VARIABLE_DECLARATION,
    kind::TYPE_ALIAS_DECLARATION,
];

pub struct SideFile {
    path: String,
    pub text: String,
    offsets: Utf16,
    tree: Option<(View, Parens)>,
    next: OnceCell<Box<SideFile>>,
}

#[derive(Default)]
pub struct Files {
    first: OnceCell<Box<SideFile>>,
}

/// Where a declaration is: its file, and the start of its name in the compiler's units.
#[derive(Default)]
pub struct Place {
    path: String,
    name: u32,
}

impl SideFile {
    fn read(path: &str) -> SideFile {
        let text = crate::engine::encoding::read_typescript(path).unwrap_or_default();
        let tree = with_side_parsed(path, &text, |parsed| {
            let semantic = SemanticBuilder::new()
                .with_build_nodes(true)
                .build(parsed.program)
                .semantic;
            (View::of(parsed.program, parsed.halves), parens_of(&semantic))
        });
        SideFile {
            path: path.to_string(),
            offsets: Utf16::of(&text),
            text,
            tree,
            next: OnceCell::new(),
        }
    }

    pub fn view(&self) -> Option<&View> {
        self.tree.as_ref().map(|(view, _)| view)
    }

    pub fn parens(&self) -> Option<&Parens> {
        self.tree.as_ref().map(|(_, parens)| parens)
    }

    fn declared_at(&self, name: u32) -> Option<Node<'_>> {
        declared_at(self.view()?, &self.offsets, name)
    }
}

/// The declaration whose name starts at an offset in the compiler's units.
fn declared_at<'v>(view: &'v View, offsets: &Utf16, name: u32) -> Option<Node<'v>> {
    let found = view
        .nodes()
        .find(|node| node.is("Identifier") && offsets.at(node.start()) == name)?;
    found.parent()
}

impl Files {
    fn iter(&self) -> impl Iterator<Item = &SideFile> {
        std::iter::successors(self.first.get(), |file| file.next.get()).map(|file| &**file)
    }

    fn file(&self, path: &str) -> &SideFile {
        let mut slot = &self.first;
        loop {
            let file = slot.get_or_init(|| Box::new(SideFile::read(path)));
            if file.path == path {
                return file;
            }
            slot = &file.next;
        }
    }

    /// The file a node of its view belongs to; none for the file being linted.
    pub fn holding(&self, node: Node) -> Option<&SideFile> {
        self.iter()
            .find(|file| file.view().is_some_and(|view| std::ptr::eq(view, node.view)))
    }

    /// `checkedDeclaration`: the class, variable or type alias a name stands for, in the file `linted` or in another
    /// file of the project. A declaration file holds no decorator and no schema, so it is not read.
    pub fn declaration_of<'v>(
        &'v self,
        types: &mut Types,
        linted: (&'v View, &str),
        identifier: Node,
    ) -> Option<Node<'v>> {
        let (view, text) = linted;
        let offsets = Utf16::of(text);
        let holder = self.holding(identifier);
        let own = types.file().to_string();
        let (path, units) = holder.map_or((own.as_str(), &offsets), |file| (file.path.as_str(), &file.offsets));
        let end = identifier.start() + identifier.name()?.len() as u32;
        let place = types.declared_place(path, (units.at(identifier.start()), units.at(end)))?;
        if place.path == own {
            declared_at(view, &offsets, place.name)
        } else {
            self.file(&place.path).declared_at(place.name)
        }
    }
}

impl Types {
    fn declared_place(&mut self, path: &str, (start, end): (u32, u32)) -> Option<Place> {
        let handle = self.identifier_in(path, start, end)?;
        let symbol = self.symbol_named(&handle, true)?;
        let place = symbol.declarations.iter().find_map(|declaration| {
            let (index, declared, path) = parse_handle(declaration)?;
            DECLARATIONS.contains(&declared).then(|| (index, path.to_string()))
        });
        let (index, path) = place.filter(|(_, path)| !is_declaration_file(path))?;
        let table = self.table_of(&path)?;
        let name = table
            .child(index, "name")
            .filter(|name| table.kind(*name) == kind::IDENTIFIER)?;
        Some(Place {
            name: table.start(name),
            path,
        })
    }

    /// The compiler's name for an identifier of any file of the project.
    fn identifier_in(&mut self, path: &str, start: u32, end: u32) -> Option<String> {
        if !self.asks_types() {
            return None;
        }
        let handle = self.session.handle(path, Some(kind::IDENTIFIER), start, end);
        self.answered(handle)
    }
}
