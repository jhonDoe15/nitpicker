//! Which function a call runs, and what the ones that JavaScript builds in do.
use super::{Meaning, World};
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, FunctionId, Id, Kind, Role};

/// List, `Map` and `Set` methods that change what they are called on.
const CHANGES: [&str; 13] = [
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
    "set",
    "add",
    "delete",
    "clear",
];
/// Methods that put their arguments into what they are called on.
const FILLS: [&str; 6] = ["push", "unshift", "splice", "fill", "set", "add"];
/// Methods that stores of packages have too.
const KEYED: [&str; 6] = ["get", "has", "set", "add", "delete", "clear"];
/// List methods that run their callback for each element.
const EACH: [&str; 14] = [
    "forEach",
    "map",
    "filter",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "reduce",
    "reduceRight",
    "sort",
    "toSorted",
];
const READS: &str = " at charAt charCodeAt codePointAt concat endsWith entries every filter find findIndex findLast \
findLastIndex flat flatMap forEach get has includes indexOf join keys lastIndexOf localeCompare map match matchAll \
normalize padEnd padStart reduce reduceRight repeat replace replaceAll search slice some split startsWith substr \
substring test exec toFixed toPrecision toISOString toString toLocaleString toLocaleDateString toLocaleTimeString \
toLowerCase toUpperCase toLocaleLowerCase toLocaleUpperCase toSorted toReversed toSpliced trim trimEnd trimStart \
values valueOf with hasOwnProperty union intersection difference symmetricDifference isSubsetOf isSupersetOf \
isDisjointFrom getTime getFullYear getMonth getDate getDay getHours getMinutes getSeconds getMilliseconds getTimezoneOffset \
getUTCFullYear getUTCMonth getUTCDate getUTCDay getUTCHours getUTCMinutes getUTCSeconds ";
/// Types whose methods are the ones above.
const HOLDERS: [&str; 10] = [
    "Map",
    "WeakMap",
    "ReadonlyMap",
    "WeakSet",
    "Date",
    "RegExp",
    "String",
    "Number",
    "Object",
    "Function",
];
const SPACES: [&str; 15] = [
    "Object",
    "Math",
    "JSON",
    "Number",
    "String",
    "Array",
    "Date",
    "Boolean",
    "BigInt",
    "Symbol",
    "Intl",
    "console",
    "performance",
    "crypto",
    "Reflect",
];
const PLAIN: [&str; 15] = [
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "Symbol",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "Array",
    "Object",
    "encodeURIComponent",
    "decodeURIComponent",
    "structuredClone",
    "Date",
];
const MADE: [&str; 17] = [
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Array",
    "Date",
    "Error",
    "TypeError",
    "RangeError",
    "SyntaxError",
    "RegExp",
    "URL",
    "URLSearchParams",
    "Object",
    "Uint8Array",
    "Float32Array",
    "Float64Array",
];

/// Functions of Node.js's `path` that only read the text they get.
const PATHS: [&str; 9] = [
    "join",
    "relative",
    "dirname",
    "basename",
    "extname",
    "normalize",
    "isAbsolute",
    "parse",
    "format",
];

pub fn changes(name: &str) -> bool {
    CHANGES.contains(&name)
}

pub fn fills(name: &str) -> bool {
    FILLS.contains(&name)
}

pub fn runs_for_each(name: &str) -> bool {
    EACH.contains(&name)
}

fn reads(name: &str) -> bool {
    READS.contains(&format!(" {name} "))
}

/// What a function that JavaScript builds in does besides giving an answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Nothing,
    /// Writes to its first argument.
    Writes,
    /// Reads the clock or chance.
    Varies,
    Logs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Called {
    Project {
        module: usize,
        function: FunctionId,
        receiver: Option<Id>,
    },
    Class {
        module: usize,
        class: usize,
    },
    /// A method of a list, `Map`, `Set`, text or date.
    Method {
        object: Id,
        name: String,
    },
    Global {
        name: String,
        does: Does,
    },
    /// A function that the function around it is handed.
    Parameter(FunctionId, usize),
    Unread,
}

fn global(space: Option<&str>, name: &str, arguments: usize) -> Called {
    let does = match (space, name) {
        (None, "Date") if arguments == 0 => Does::Varies,
        (None, _) => Does::Nothing,
        (Some("console"), _) => Does::Logs,
        (Some("Math"), "random") | (Some("Date"), "now") => Does::Varies,
        (Some("performance" | "crypto"), _) => Does::Varies,
        (Some("Object" | "Reflect"), "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf") => {
            Does::Writes
        }
        (Some("Reflect"), _) => return Called::Unread,
        _ => Does::Nothing,
    };
    Called::Global {
        name: space.map_or_else(|| name.to_string(), |space| format!("{space}.{name}")),
        does,
    }
}

impl World {
    pub fn called(&self, module: usize, call: Id) -> Called {
        let code = self.module(module);
        let Kind::Call { callee, given, makes } = code.kind(call) else {
            return Called::Unread;
        };
        if let Kind::Global(name) = code.kind(*callee) {
            let known = if *makes {
                MADE.contains(&name.as_str())
            } else {
                PLAIN.contains(&name.as_str())
            };
            return if known {
                global(None, name, given.len())
            } else {
                Called::Unread
            };
        }
        match self.meaning(module, *callee) {
            Meaning::Function(home, function) if !makes => {
                let receiver = match code.kind(*callee) {
                    Kind::Member { object, .. } => Some(*object),
                    _ => None,
                };
                return Called::Project {
                    module: home,
                    function,
                    receiver,
                };
            }
            Meaning::Class(home, class) if *makes => return Called::Class { module: home, class },
            _ if *makes => return Called::Unread,
            _ => {}
        }
        if let Some(name) = self.path_function(module, *callee) {
            return Called::Global {
                name: format!("path.{name}"),
                does: Does::Nothing,
            };
        }
        match code.kind(*callee) {
            Kind::Member { object, name } => self.method_called(module, *object, name, given.len()),
            Kind::Name(symbol) => self.parameter(module, *symbol),
            _ => Called::Unread,
        }
    }

    /// The function of Node.js's `path` that a name stands for: `join`, `path.join` or `path.posix.join`.
    fn path_function(&self, module: usize, id: Id) -> Option<String> {
        let code = self.module(module);
        let imported = |id: Id| match code.kind(id) {
            Kind::Name(symbol) => match &code.symbols[*symbol].role {
                Role::Import(source, name) if source.trim_start_matches("node:") == "path" => Some(name.clone()),
                _ => None,
            },
            _ => None,
        };
        let name = match code.kind(id) {
            Kind::Member { object, name } => {
                let whole =
                    |name: Option<String>| name.is_none_or(|name| ["default", "posix", "win32"].contains(&&*name));
                let space = match code.kind(*object) {
                    Kind::Member { object, name } if name == "posix" || name == "win32" => imported(*object),
                    _ => imported(*object),
                };
                space.filter(|space| whole(space.clone())).map(|_| name.clone())
            }
            _ => imported(id).flatten(),
        };
        name.filter(|name| PATHS.contains(&name.as_str()))
    }

    pub fn parameter(&self, module: usize, symbol: usize) -> Called {
        let code = self.module(module);
        let named = &code.symbols[symbol];
        match named.sources.first() {
            Some(source) if named.assigned.is_empty() && source.path.is_empty() => match source.from {
                From::Parameter(function, index) => Called::Parameter(function, index),
                _ => Called::Unread,
            },
            _ => Called::Unread,
        }
    }

    fn method_called(&self, module: usize, object: Id, name: &str, arguments: usize) -> Called {
        let code = self.module(module);
        if let Kind::Global(space) = code.kind(object) {
            let known = SPACES.contains(&space.as_str());
            return if known {
                global(Some(space), name, arguments)
            } else {
                Called::Unread
            };
        }
        if !changes(name) && !reads(name) || !self.is_plain_holder(module, object, name) {
            return Called::Unread;
        }
        Called::Method {
            object,
            name: name.to_string(),
        }
    }

    /// Whether the methods of a value are those of a list, a `Map` and the like, as far as the code shows.
    fn is_plain_holder(&self, module: usize, object: Id, name: &str) -> bool {
        let code = self.module(module);
        if let Kind::Name(symbol) = code.kind(object)
            && matches!(code.symbols[*symbol].role, Role::Import(..) | Role::Class(_))
            && !matches!(self.meaning(module, object), Meaning::Value(..))
        {
            return false;
        }
        if KEYED.contains(&name) && self.is_of_library(module, object) {
            return false;
        }
        let owner = self.type_of(module, object);
        self.holds_values(&owner.written, name)
    }

    /// The object is what a function of an installed package gives, so its methods may be the package's own.
    fn is_of_library(&self, module: usize, object: Id) -> bool {
        let Meaning::Value(home, call) = self.meaning(module, object) else {
            return false;
        };
        match self.module(home).kind(call) {
            Kind::Call { callee, .. } => matches!(self.meaning(home, *callee), Meaning::Library),
            _ => false,
        }
    }

    fn holds_values(&self, written: &Type, name: &str) -> bool {
        match written {
            Type::Shape { members, .. } => members.iter().all(|(known, _)| known != name),
            Type::Named(known, _) => HOLDERS.contains(&known.as_str()),
            Type::Instance(_) | Type::Function(_) => false,
            Type::Union(parts) => parts.iter().all(|part| self.holds_values(part, name)),
            _ => true,
        }
    }
}
