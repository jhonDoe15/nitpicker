//! `filter-sites.mts`: the ORM calls that take a filter, and the filter each one takes.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{descendants, key_name, member_name};
use crate::typescript::types::tables::kind as k;

const WHERE: &str = "where";

/// What a query does with the rows its filter lets through.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Write,
    Record,
    List,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Client {
    Prisma,
    Typeorm,
}

impl Client {
    pub fn name(self) -> &'static str {
        match self {
            Client::Prisma => "Prisma",
            Client::Typeorm => "TypeORM",
        }
    }
}

struct Method {
    name: &'static str,
    reach: Reach,
    clients: &'static [Client],
    /// The filter is the argument itself, not its `where`.
    bare: bool,
}

const PRISMA: &[Client] = &[Client::Prisma];
const TYPEORM: &[Client] = &[Client::Typeorm];
const EITHER: &[Client] = &[Client::Prisma, Client::Typeorm];

const fn method(name: &'static str, reach: Reach, clients: &'static [Client], bare: bool) -> Method {
    Method {
        name,
        reach,
        clients,
        bare,
    }
}

const METHODS: [Method; 18] = [
    method("deleteMany", Reach::Write, PRISMA, false),
    method("updateMany", Reach::Write, PRISMA, false),
    method("updateManyAndReturn", Reach::Write, PRISMA, false),
    method("findFirst", Reach::Record, PRISMA, false),
    method("findFirstOrThrow", Reach::Record, PRISMA, false),
    method("findMany", Reach::List, PRISMA, false),
    method("aggregate", Reach::List, PRISMA, false),
    method("groupBy", Reach::List, PRISMA, false),
    method("count", Reach::List, EITHER, false),
    method("findOne", Reach::Record, TYPEORM, false),
    method("findOneOrFail", Reach::Record, TYPEORM, false),
    method("findOneBy", Reach::Record, TYPEORM, true),
    method("findOneByOrFail", Reach::Record, TYPEORM, true),
    method("find", Reach::List, TYPEORM, false),
    method("findBy", Reach::List, TYPEORM, true),
    method("findAndCount", Reach::List, TYPEORM, false),
    method("findAndCountBy", Reach::List, TYPEORM, true),
    method("countBy", Reach::List, TYPEORM, true),
];

pub struct Site {
    pub call: At,
    pub callee: At,
    pub method: &'static str,
    pub reach: Reach,
    pub clients: &'static [Client],
    pub filter: At,
}

fn where_of(options: &At) -> Option<At> {
    options.listed("properties").iter().find_map(|property| {
        let name = property
            .child("name")
            .filter(|name| key_name(name).as_deref() == Some(WHERE))?;
        match property.kind() {
            k::PROPERTY_ASSIGNMENT => property.child("initializer"),
            k::SHORTHAND_PROPERTY_ASSIGNMENT => Some(name),
            _ => None,
        }
    })
}

fn site_of(node: &At) -> Option<Site> {
    let callee = node
        .child("expression")
        .filter(|callee| node.is(k::CALL_EXPRESSION) && callee.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    let name = member_name(&callee)?;
    let method = METHODS.iter().find(|method| method.name == name)?;
    let argument = node
        .listed("arguments")
        .into_iter()
        .find(|argument| argument.is(k::OBJECT_LITERAL_EXPRESSION))?;
    let filter = if method.bare { argument } else { where_of(&argument)? };
    Some(Site {
        call: node.clone(),
        callee,
        method: method.name,
        reach: method.reach,
        clients: method.clients,
        filter,
    })
}

/// Whether the text can hold such a call at all, asked before the compiler's tree is.
pub fn may_filter(text: &str) -> bool {
    text.contains(WHERE) || METHODS.iter().any(|method| method.bare && text.contains(method.name))
}

/// `filterSites`.
pub fn sites_in(root: &At) -> Vec<Site> {
    descendants(root).iter().filter_map(site_of).collect()
}
