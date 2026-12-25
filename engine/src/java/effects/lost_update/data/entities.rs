use super::super::values::names::plain;
use super::Library;
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ACC_STATIC, Field};
use crate::java::bytecode::descriptor::object_name;
use crate::java::effects::classes::annotations::{self, Annotated, find_any};
use crate::java::effects::classes::index::{ClassIndex, Header};
use crate::java::effects::jpa::entities::element_type;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;

const ACC_TRANSIENT: u32 = 0x0080;
const ENTITY: &[&str] = &["Ljakarta/persistence/Entity;", "Ljavax/persistence/Entity;"];
const DOCUMENT: &[&str] = &["Lorg/springframework/data/mongodb/core/mapping/Document;"];
const VERSION: &[&str] = &["Ljakarta/persistence/Version;", "Ljavax/persistence/Version;"];
const DATA_VERSION: &[&str] = &["Lorg/springframework/data/annotation/Version;"];
const PLUS_VERSION: &[&str] = &["Lcom/baomidou/mybatisplus/annotation/Version;"];
const COLUMN: &[&str] = &["Ljakarta/persistence/Column;", "Ljavax/persistence/Column;"];
const PLUS_COLUMN: &[&str] = &["Lcom/baomidou/mybatisplus/annotation/TableField;"];
const TABLE: &[&str] = &[
    "Ljakarta/persistence/Table;",
    "Ljavax/persistence/Table;",
    "Lcom/baomidou/mybatisplus/annotation/TableName;",
];
const ID: &[&str] = &[
    "Ljakarta/persistence/Id;",
    "Ljavax/persistence/Id;",
    "Lorg/springframework/data/annotation/Id;",
    "Lcom/baomidou/mybatisplus/annotation/TableId;",
];
const NOT_STORED: &[&str] = &[
    "Ljakarta/persistence/Transient;",
    "Ljavax/persistence/Transient;",
    "Lorg/springframework/data/annotation/Transient;",
    "Lorg/hibernate/annotations/Formula;",
    "Lorg/springframework/data/annotation/ReadOnlyProperty;",
    "Lorg/hibernate/annotations/Generated;",
];
const TO_ONE_OF_MANY: &[&str] = &[
    "Ljakarta/persistence/ManyToOne;",
    "Ljavax/persistence/ManyToOne;",
    "Ljakarta/persistence/ManyToMany;",
    "Ljavax/persistence/ManyToMany;",
];
const RELATIONS: &[&str] = &[
    "Ljakarta/persistence/OneToOne;",
    "Ljavax/persistence/OneToOne;",
    "Ljakarta/persistence/OneToMany;",
    "Ljavax/persistence/OneToMany;",
];
const IMMUTABLE: &str = "Lorg/hibernate/annotations/Immutable;";
const LOCKING: &str = "Lorg/hibernate/annotations/OptimisticLocking;";
const EXCLUDED: &str = "Lorg/hibernate/annotations/OptimisticLock;";
const NUMBERS: &[&str] = &[
    "I",
    "J",
    "S",
    "B",
    "F",
    "D",
    "Ljava/lang/Integer;",
    "Ljava/lang/Long;",
    "Ljava/lang/Short;",
    "Ljava/lang/Double;",
    "Ljava/lang/Float;",
    "Ljava/math/BigDecimal;",
    "Ljava/math/BigInteger;",
    "Ljava/lang/Byte;",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Versioning {
    None,
    Compared,
    ColumnLeftOut,
    ComparedInTransaction,
    Unknown,
}

pub struct Relation {
    pub target: String,
    pub shared: bool,
}

type Lineage = Rc<[Option<Header>]>;

pub struct Tables<'a> {
    pub index: &'a ClassIndex,
    pub ids: RefCell<FxHashMap<String, Option<String>>>,
    pub lineages: RefCell<FxHashMap<String, Lineage>>,
}

struct Property<'h> {
    field: &'h Field,
    getter: Vec<&'h Annotation>,
}

impl Property<'_> {
    fn annotation(&self, descs: &[&str]) -> Option<&Annotation> {
        let on_getter = || self.getter.iter().find(|one| descs.contains(&&*one.desc)).copied();
        self.field.any_annotation(descs).or_else(on_getter)
    }
}

pub fn number(desc: &str) -> bool {
    NUMBERS.contains(&desc)
}

impl Tables<'_> {
    pub fn library(&self, class: &str) -> Option<Library> {
        let header = self.index.header(class);
        let class = header.class()?;
        let has = |descs: &[&str]| find_any(descs, class.visible(), class.invisible()).is_some();
        if has(ENTITY) {
            return Some(Library::Jpa);
        }
        has(DOCUMENT).then_some(Library::Mongo)
    }

    fn lineage(&self, class: &str) -> Lineage {
        if let Some(known) = self.lineages.borrow().get(class) {
            return known.clone();
        }
        let ancestors = self.index.ancestors(class);
        let own = ancestors
            .order
            .iter()
            .map(|name| &**name)
            .filter(|name| !name.starts_with("java/"));
        let found: Lineage = std::iter::once(class)
            .chain(own)
            .map(|name| self.index.library(name))
            .collect();
        self.lineages.borrow_mut().insert(class.to_string(), found.clone());
        found
    }

    fn property<T>(&self, class: &str, name: &str, ask: impl Fn(&Property) -> T) -> Option<T> {
        self.lineage(class).iter().flatten().find_map(|header| {
            let class = header.class()?;
            let field = class
                .fields
                .iter()
                .find(|field| plain(&field.name) == plain(name) && field.access & ACC_STATIC == 0)?;
            let wanted = format!("get{}", plain(name));
            let getters = class.methods.iter().filter(|method| {
                method.desc.starts_with("()") && (plain(&method.name) == wanted || &*method.name == name)
            });
            let getter = getters
                .flat_map(crate::java::effects::classes::annotations::Annotated::annotations)
                .collect();
            Some(ask(&Property { field, getter }))
        })
    }

    pub fn stored(&self, class: &str, name: &str) -> bool {
        let kept = |property: &Property| {
            let column = property.annotation(COLUMN);
            let written = annotations::value(column, "updatable") != Some(&Element::Boolean(false));
            let plus = property.annotation(PLUS_COLUMN);
            let plain = plus.is_none_or(|plus| {
                annotations::value(Some(plus), "exist") != Some(&Element::Boolean(false))
                    && annotations::value(Some(plus), "update").is_none()
                    && annotations::enum_value(Some(plus), "updateStrategy") != Some("NEVER")
            });
            let versions = [VERSION, DATA_VERSION, PLUS_VERSION]
                .iter()
                .any(|descs| property.annotation(descs).is_some());
            let given = property.annotation(NOT_STORED).is_some() || versions;
            let transient = property.field.access & ACC_TRANSIENT != 0;
            number(&property.field.desc) && written && plain && !given && !transient
        };
        let never_written = |header: &Header| {
            header
                .class()
                .is_some_and(|class| class.annotation(IMMUTABLE).is_some())
        };
        !self.lineage(class).iter().flatten().any(never_written) && self.property(class, name, kept).unwrap_or(false)
    }

    fn versioned(&self, class: &str, descs: &[&str]) -> Option<bool> {
        let lineage = self.lineage(class);
        if lineage.iter().any(Option::is_none) {
            return None;
        }
        let has = |header: &Header| {
            header.class().is_some_and(|class| {
                class.fields.iter().any(|field| field.any_annotation(descs).is_some())
                    || class
                        .methods
                        .iter()
                        .any(|method| method.any_annotation(descs).is_some())
            })
        };
        Some(lineage.iter().flatten().any(has))
    }

    pub fn versioning(&self, class: &str, name: &str, library: Library) -> Versioning {
        let descs = match library {
            Library::Jpa => VERSION,
            Library::Mongo | Library::Jdbc => DATA_VERSION,
            Library::MyBatis => PLUS_VERSION,
        };
        let locking = self.lineage(class).iter().flatten().find_map(|header| {
            let found = header.class()?.annotation(LOCKING)?;
            Some(
                annotations::enum_value(Some(found), "type")
                    .unwrap_or("VERSION")
                    .to_string(),
            )
        });
        match (self.versioned(class, descs), locking.as_deref()) {
            (None, _) | (_, Some("NONE")) => Versioning::Unknown,
            (_, Some("ALL" | "DIRTY")) => Versioning::ComparedInTransaction,
            (Some(false), _) => Versioning::None,
            (Some(true), _) => {
                let left_out = |property: &Property| {
                    let found = property.annotation(&[EXCLUDED]);
                    annotations::value(found, "excluded") == Some(&Element::Boolean(true))
                };
                let out = self.property(class, name, left_out).unwrap_or(false);
                if out {
                    Versioning::ColumnLeftOut
                } else {
                    Versioning::Compared
                }
            }
        }
    }

    pub fn id(&self, class: &str) -> Option<String> {
        if let Some(known) = self.ids.borrow().get(class) {
            return known.clone();
        }
        let found = self.find_id(class);
        self.ids.borrow_mut().insert(class.to_string(), found.clone());
        found
    }

    fn find_id(&self, class: &str) -> Option<String> {
        let mut found = Vec::new();
        for header in self.lineage(class).iter().flatten() {
            for field in header.class().map_or(&[][..], |class| &class.fields) {
                if self.property(class, &field.name, |property| property.annotation(ID).is_some()) == Some(true) {
                    found.push(field.name.to_string());
                }
            }
        }
        match &found[..] {
            [] => self.property(class, "id", |_| "id".to_string()),
            [one] => Some(one.clone()),
            _ => None,
        }
    }

    pub fn relation(&self, class: &str, name: &str) -> Option<Relation> {
        let read = |property: &Property| {
            let shared = property.annotation(TO_ONE_OF_MANY).is_some();
            let related = shared || property.annotation(RELATIONS).is_some();
            let target = element_type(property.field.signature.as_deref())
                .or_else(|| object_name(&property.field.desc).map(String::from));
            target.filter(|_| related).map(|target| Relation { target, shared })
        };
        self.property(class, name, read).flatten()
    }

    pub fn is_table(&self, class: &str, table: &str) -> bool {
        let simple = class.rsplit(['/', '$']).next().unwrap_or(class);
        let header = self.index.header(class);
        let named = header.class().and_then(|class| {
            let own = annotations::strings(class.any_annotation(TABLE), "name").into_iter();
            let value = annotations::strings(class.any_annotation(TABLE), "value");
            let entity = annotations::strings(class.any_annotation(ENTITY), "name");
            own.chain(value).chain(entity).find(|name| plain(name) == plain(table))
        });
        named.is_some() || plain(simple) == plain(table)
    }

    pub fn column(&self, class: &str, name: &str) -> String {
        let named = self.property(class, name, |property| {
            let column = property.annotation(COLUMN).or_else(|| property.annotation(PLUS_COLUMN));
            let names = annotations::strings(column, "name")
                .into_iter()
                .chain(annotations::strings(column, "value"));
            names.filter(|name| !name.is_empty()).map(|name| plain(&name)).next()
        });
        named.flatten().unwrap_or_else(|| plain(name))
    }
}
