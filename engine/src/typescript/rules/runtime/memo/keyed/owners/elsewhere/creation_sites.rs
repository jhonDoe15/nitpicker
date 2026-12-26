//! Ported from `elsewhere/creation-sites.mts`: every place in the program that creates a class or calls a factory.
use super::calls::{called_by, is_child};
use super::references::{MemberNames, Names, module_name_of, references_to};
use crate::typescript::rules::effects::flow::is_class_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::typed::design::syntax::is_type_node;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind as k, type_flags};
use regex::Regex;
use std::sync::LazyLock;

static BUILT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.d\.[cm]?ts$").expect("pattern"));
const MEMBERS: [u32; 5] = [
    k::METHOD_DECLARATION,
    k::METHOD_SIGNATURE,
    k::PROPERTY_ASSIGNMENT,
    k::PROPERTY_DECLARATION,
    k::PROPERTY_SIGNATURE,
];
const MENTIONS: [u32; 7] = [
    k::QUALIFIED_NAME,
    k::IMPORT_CLAUSE,
    k::EXPORT_ASSIGNMENT,
    k::IMPORT_SPECIFIER,
    k::EXPORT_SPECIFIER,
    k::BINDING_ELEMENT,
    k::PROPERTY_ACCESS_EXPRESSION,
];

/// Where a maker is used: the calls that create it and the classes that extend it.
#[derive(Default)]
pub struct Places {
    pub creations: Vec<At>,
    pub subclasses: Vec<At>,
}

/// What a use of the name of a maker has to be declared by to stand for it.
struct Maker {
    handle: String,
    kind: u32,
    name: String,
    module: String,
    is_member: bool,
    /// The members of the types that the class or the object of a member keeps to.
    promised: Vec<String>,
}

fn member_of(maker: &At) -> Option<At> {
    let near = [Some(maker.clone()), maker.parent()];
    near.into_iter()
        .flatten()
        .filter(|_| !is_class_like(maker.kind()))
        .find(|node| MEMBERS.contains(&node.kind()))
}

fn name_of_maker(maker: &At) -> Option<String> {
    if let Some(name) = member_of(maker).and_then(|member| member.child("name")?.identifier()) {
        return Some(name);
    }
    if is_class_like(maker.kind()) || maker.is(k::FUNCTION_DECLARATION) {
        return maker.child("name")?.identifier();
    }
    maker
        .parent()
        .filter(|parent| parent.is(k::VARIABLE_DECLARATION))?
        .child("name")?
        .identifier()
}

fn is_renamed(parent: &At) -> bool {
    (parent.is(k::EXPORT_SPECIFIER) || parent.is(k::BINDING_ELEMENT)) && parent.child("propertyName").is_some()
}

fn is_bound(node: &At) -> bool {
    node.is(k::PROPERTY_ACCESS_EXPRESSION)
        && node.child("name").and_then(|name| name.identifier()).as_deref() == Some("bind")
}

fn is_mention(parent: &At) -> bool {
    let compared = || {
        parent
            .child("operatorToken")
            .is_some_and(|operator| operator.is(k::INSTANCE_OF_KEYWORD))
    };
    let mentioned = MENTIONS.contains(&parent.kind()) && !is_bound(parent);
    is_type_node(parent.kind()) || mentioned || (parent.is(k::BINARY_EXPRESSION) && compared())
}

fn is_handed_on(reference: &At, maker: &At) -> bool {
    let Some(parent) = reference.parent() else { return false };
    let names_member = || MEMBERS.contains(&parent.kind()) && is_child(&parent, "name", reference);
    let declared = parent.same(maker) || maker.parent().is_some_and(|holder| holder.same(&parent)) || names_member();
    let inherited = || parent.parent().is_some_and(|clause| clause.is(k::HERITAGE_CLAUSE));
    let specialised = parent.is(k::EXPRESSION_WITH_TYPE_ARGUMENTS) && !inherited();
    specialised || is_renamed(&parent) || !(is_mention(&parent) || declared)
}

/// `subclassBy`: the class that extends the maker at this reference.
fn subclass_by(reference: &At) -> Option<At> {
    let clause = reference
        .parent()
        .filter(|parent| parent.is(k::EXPRESSION_WITH_TYPE_ARGUMENTS))?
        .parent()?;
    let extends = clause.is(k::HERITAGE_CLAUSE) && !clause.table.data_bit(clause.index, 24);
    clause.parent().filter(|class| extends && is_class_like(class.kind()))
}

/// `contractsOf`: the types that the class or the object literal of a member keeps to.
fn contracts_of(types: &mut Types, member: &At) -> Vec<Type> {
    let Some(holder) = member.parent() else {
        return Vec::new();
    };
    if holder.is(k::OBJECT_LITERAL_EXPRESSION) {
        return types.contextual_type_at(&holder.handle()).into_iter().collect();
    }
    let kept_to = holder
        .listed("heritageClauses")
        .into_iter()
        .flat_map(|clause| clause.listed("types"));
    kept_to
        .filter_map(|base| types.type_at_handle(&base.handle()))
        .collect()
}

fn is_signature(declaration: &str) -> bool {
    let signed = |kind: u32| kind == k::METHOD_SIGNATURE || kind == k::FUNCTION_TYPE;
    parse_handle(declaration)
        .is_some_and(|(_, kind, path)| signed(kind) && !is_declaration_file(path) && !path.contains("/node_modules/"))
}

impl Maker {
    fn read(types: &mut Types, maker: &At, name: &str) -> Self {
        let member = member_of(maker);
        let contracts = member
            .as_ref()
            .map(|member| contracts_of(types, member))
            .unwrap_or_default();
        let kept_to = contracts.iter().filter_map(|contract| types.property(contract, name));
        let promised = kept_to.flat_map(|property| property.declarations.clone()).collect();
        let module = module_name_of(&maker.path).to_string();
        Maker {
            handle: maker.handle(),
            kind: maker.kind(),
            name: name.to_string(),
            module,
            is_member: member.is_some(),
            promised,
        }
    }

    fn is_declared_by(&self, types: &mut Types, declaration: &str) -> bool {
        if self.handle == declaration || self.promised.iter().any(|promised| promised == declaration) {
            return true;
        }
        if self.promised.is_empty() {
            return false;
        }
        let holder = At::of(types, declaration)
            .and_then(|node| node.parent())
            .map(|parent| parent.handle());
        holder.is_some_and(|holder| self.promised.contains(&holder))
    }

    fn fits(&self, types: &mut Types, found: &Type) -> bool {
        let own = types.type_at_handle(&self.handle);
        self.promised.is_empty() || own.is_none_or(|own| types.is_assignable(&own, found))
    }

    /// `declarationsAt`: what the type of the reference is declared by, and the property it reads.
    fn declarations_at(types: &mut Types, reference: &At, kind: &Type) -> Vec<String> {
        let mut found = types
            .symbol(kind)
            .map(|symbol| symbol.declarations.clone())
            .unwrap_or_default();
        let property = reference
            .child("name")
            .filter(|_| reference.is(k::PROPERTY_ACCESS_EXPRESSION));
        let symbol = property.and_then(|name| types.symbol_named(&name.handle(), false));
        found.extend(symbol.iter().flat_map(|symbol| symbol.declarations.iter().cloned()));
        found
    }

    /// `isBuiltCopy`: the declaration that a build of the project wrote for the maker.
    fn is_built_copy(&self, types: &mut Types, declaration: &str) -> bool {
        let Some((_, kind, path)) = parse_handle(declaration) else {
            return false;
        };
        let written = is_declaration_file(path) && !path.contains("/node_modules/") && kind == self.kind;
        let beside = || module_name_of(&BUILT.replace(path, ".ts")) == self.module;
        written
            && beside()
            && At::of(types, declaration)
                .and_then(|node| name_of_maker(&node))
                .as_ref()
                == Some(&self.name)
    }

    /// `isMaker` and `mayBeMaker`: whether the reference stands for the maker, `None` when it can't.
    fn stands_at(&self, types: &mut Types, reference: &At) -> Option<bool> {
        let kind = types.type_at_handle(&reference.handle())?;
        let declarations = Self::declarations_at(types, reference, &kind);
        if declarations
            .iter()
            .any(|declaration| self.is_declared_by(types, declaration))
        {
            return Some(true);
        }
        if !self.is_member {
            return declarations
                .iter()
                .any(|declaration| self.is_built_copy(types, declaration))
                .then_some(false);
        }
        let untyped = declarations.is_empty() || kind.flags & type_flags::ANY != 0;
        let unknown = untyped && called_by(reference).is_some();
        let signed = |types: &mut Types| declarations.iter().any(|each| is_signature(each)) && self.fits(types, &kind);
        (unknown || signed(types)).then_some(false)
    }
}

/// `placesOf`: `None` when nobody in view creates or extends it, or it is handed on as a value.
pub fn places_of(types: &mut Types, maker: &At, members: &mut MemberNames) -> Option<Places> {
    let own = name_of_maker(maker)?;
    let wanted = Maker::read(types, maker, &own);
    let names = Names {
        own,
        module: module_name_of(&maker.path).to_string(),
        is_member: wanted.is_member,
    };
    let mut places = Places::default();
    let mut found = false;
    for reference in references_to(types, &names, &maker.path, members) {
        let (creation, subclass) = (called_by(&reference), subclass_by(&reference));
        if creation.is_none() && subclass.is_none() && !is_handed_on(&reference, maker) {
            continue;
        }
        let Some(exact) = wanted.stands_at(types, &reference) else {
            continue;
        };
        found |= exact;
        match (creation, subclass) {
            (Some(creation), _) => places.creations.push(creation),
            (None, subclass) => places.subclasses.push(subclass?),
        }
    }
    (found && types.refused.is_none()).then_some(places)
}
