use super::BEHIND;
use crate::engine::source::SourceFile;
use crate::rust::bindings::{base, head, written_path};
use crate::rust::rules::crates::{model_of, resolved_type_name};
use crate::rust::rules::per_item::graph::declared;
use crate::rust::rules::support::{View, in_test};
use crate::rust::tree::RustTree;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Default)]
pub struct Facts {
    pub fields: Vec<((String, String), String)>,
    pub returns: Vec<(String, String)>,
    pub declared: Vec<String>,
    pub traits: Vec<String>,
    pub implemented: Vec<(String, Option<String>)>,
    pub read_through: Vec<String>,
}

struct Kept {
    tree: Rc<RustTree>,
    path: String,
    facts: Arc<Facts>,
}

thread_local! {
    static LAST: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

fn outer(view: &View, node: u32, kinds: &[&str]) -> Option<u32> {
    std::iter::successors(view.parent(node), |at| view.parent(*at)).find(|at| kinds.contains(&view.kind(*at)))
}

fn bound_of(view: &View, item: u32, name: &str) -> Option<u32> {
    let listed = view
        .field(item, "type_parameters")
        .map(|list| view.children(list).to_vec())
        .unwrap_or_default();
    let clauses = view
        .children(item)
        .iter()
        .filter(|part| view.kind(**part) == "where_clause");
    let clauses = clauses.flat_map(|clause| view.children(*clause)).copied();
    let named = |part: &u32| {
        let written = view.field(*part, "name").or_else(|| view.field(*part, "left"));
        written.is_some_and(|written| view.text(written) == name)
    };
    let bounds = listed
        .into_iter()
        .chain(clauses)
        .filter(named)
        .find_map(|part| view.field(part, "bounds"))?;
    let kinds = ["type_identifier", "scoped_type_identifier"];
    view.children(bounds)
        .iter()
        .copied()
        .find(|bound| kinds.contains(&view.kind(*bound)))
}

fn generic(view: &View, node: u32, name: &str) -> Option<u32> {
    std::iter::successors(view.parent(node), |at| view.parent(*at)).find_map(|item| bound_of(view, item, name))
}

pub fn written(view: &View, node: u32) -> String {
    let model = model_of(view.file);
    let text = view.text(node);
    if text == "Self" || text.contains("<Self") {
        let own = outer(view, node, &["impl_item"]).and_then(|item| view.field(item, "type"));
        let own = own.map(|own| written_path(view, &model, own)).unwrap_or_default();
        return written_path(view, &model, node).replace("Self", &own);
    }
    let name = head(text);
    match generic(view, node, name).filter(|_| !name.is_empty() && !name.contains(':')) {
        Some(bound) => text.replacen(name, &format!("{BEHIND}{}", written_path(view, &model, bound)), 1),
        None => written_path(view, &model, node),
    }
}

fn shape(view: &View, item: u32, found: &mut Facts) -> Option<()> {
    let owner = resolved_type_name(view, &model_of(view.file), view.field(item, "name")?)?;
    let body = view.field(item, "body")?;
    let named = view.kind(body) == "field_declaration_list";
    let mut at = 0;
    for member in view.children(body) {
        let kind = if named {
            view.field(*member, "type")
        } else {
            Some(*member)
        };
        let positional = view.nodes[*member as usize].field == Some("type");
        let Some(kind) = kind.filter(|_| named || positional) else {
            continue;
        };
        let name = view
            .field(*member, "name")
            .filter(|_| named)
            .map(|name| view.text(name).to_string());
        found.fields.push((
            (owner.clone(), name.unwrap_or_else(|| at.to_string())),
            written(view, kind),
        ));
        at += 1;
    }
    Some(())
}

fn implementation(view: &View, item: u32, found: &mut Facts) -> Option<()> {
    let model = model_of(view.file);
    let named = view.field(item, "trait")?;
    let named = if view.kind(named) == "generic_type" {
        view.field(named, "type")?
    } else {
        named
    };
    let owner = view.field(item, "type")?;
    let blanket = generic(view, owner, head(view.text(owner))).is_some();
    let owner = Some(head(&written_path(view, &model, owner)).to_string()).filter(|_| !blanket);
    if base(view.text(named)) == "Deref" {
        found.read_through.extend(owner);
        return Some(());
    }
    found.implemented.push((written_path(view, &model, named), owner));
    Some(())
}

fn read(view: &View) -> Facts {
    let mut found = Facts::default();
    for item in view
        .all()
        .filter(|node| view.kind(*node).ends_with("_item"))
        .filter(|item| !in_test(view, *item))
    {
        match view.kind(item) {
            "struct_item" => {
                shape(view, item, &mut found);
            }
            "impl_item" => {
                implementation(view, item, &mut found);
            }
            "trait_item" => {
                let name = view.field(item, "name");
                found
                    .traits
                    .extend(name.and_then(|name| resolved_type_name(view, &model_of(view.file), name)));
            }
            "function_item" => {
                let Some(key) = declared(view, item) else { continue };
                let returns = view.field(item, "return_type").map(|kind| written(view, kind));
                found.returns.extend(returns.map(|returns| (key.clone(), returns)));
                found.declared.push(key);
            }
            _ => {}
        }
    }
    found
}

impl Facts {
    pub fn of(file: &SourceFile) -> Arc<Facts> {
        let tree = RustTree::shared(file);
        LAST.with(|last| {
            let mut last = last.borrow_mut();
            if let Some(kept) = last
                .as_ref()
                .filter(|kept| Rc::ptr_eq(&kept.tree, &tree) && kept.path == file.path)
            {
                return kept.facts.clone();
            }
            let facts = Arc::new(read(&View::of(file)));
            *last = Some(Kept {
                tree,
                path: file.path.clone(),
                facts: facts.clone(),
            });
            facts
        })
    }
}
