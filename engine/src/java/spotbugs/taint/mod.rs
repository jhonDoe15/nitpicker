//! The taint layer that FindSecBugs' injection patterns share, rebuilt on the engine's flow graph from what
//! SpotBugs 4.9.8 with FindSecBugs 1.14.0 reports on test code. A value is safe, unknown or tainted; a sink is
//! reported at priority 1 for a tainted value, 2 for an unknown one, and not at all for a safe one; log forging and a few
//! others are one priority lower (`injection::priority`).
//!
//! What the experiments show, and what this follows:
//! - Safe: literals (`null` too), compile-time constants, `+` of constants that the compiler folds, a new empty
//!   `StringBuilder`, collection or array, and what the measured JDK methods (`jdk-taint.tsv`) make of safe values.
//! - Unknown: parameters, `this`, instance fields, fields of other classes, results of methods with neither a
//!   table row nor a body in the run (library methods, interface and abstract methods), lambdas and the values
//!   their bodies capture, caught exceptions.
//! - Tainted: what the servlet request methods listed in the table return, and parameters with an annotation
//!   FindSecBugs takes as request input (`flow::SOURCES`, by full name).
//! - Input (hardened engine only): other request input, recognisable from types: the parameters of the actions of a
//!   Play 1 controller (public static methods of a subclass of `play.mvc.Controller`), and of the Jakarta JAX-RS
//!   and Spring `@CookieValue` annotations. FindSecBugs sees them as unknown and so does the exact engine.
//! - A string `+` that the compiler does not fold is unknown whatever its parts are: javac compiles it to one
//!   `invokedynamic` call that the layer cannot see into, so a tainted part gives unknown too. For release 8 and
//!   older javac compiles it to `StringBuilder.append` calls instead, so it is as bad as its worst part and comes
//!   from the parameters of every part.
//! - Values are followed through locals, branches and loops (a merge keeps the worst), array elements, and the
//!   contents of builders and collections: appending to a builder or adding to a collection held in a local
//!   makes the local as bad as what was added, also through a chain of `append` calls. A copy of the local into
//!   another one is not changed by calls on the copy.
//! - A local handed to a method without a table row or a body in the run is unknown afterwards, unless it is a
//!   string, a boxed primitive or a primitive. The table says which JDK methods leave their arguments alone.
//! - A call to a method of the run with a body is worked out from that body: the result follows the parameters
//!   it comes from, and parameters the body appends to take what was appended. The body of the method the call
//!   names is used, not those of overriding methods. A call that goes round in a circle is unknown.
//! - A static field of the class being reported takes what its static initializer stores; one the initializer
//!   does not store is tainted when a method of the class stores a tainted value, otherwise unknown. Static fields
//!   read while working out a called method are unknown.
//! - A sink in a method that its parameter reaches is reported at priority 1 when some call in the run hands that
//!   parameter a tainted value, directly or through the parameters of other methods; `new`, `this(...)` and
//!   `super(...)` hand constructors their parameters the same way.
mod alike;
mod calls;
mod capped;
mod derived;
mod flow;
mod hashes;
mod injection;
pub(crate) mod jdk;
mod kinds;
pub mod lines;
mod markup;
mod origins;
mod pattern;
mod redos;
mod servlet;
mod shape;
mod sinks;
mod statics;

pub use calls::Summaries;
pub use derived::Derived;
pub use hashes::hashes;
pub use redos::redos;
pub use sinks::injections;

/// How bad a value is, worst last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    #[default]
    Safe,
    Unknown,
    /// Request input FindSecBugs does not know as such (`flow::input`): unknown to it, so reported at the priority
    /// of an unknown value, but kept by the hardened engine where it drops values of unknown origin.
    Input,
    Tainted,
}

/// What a value is: its own level, the parameters of the method being worked out that it also comes from, and the
/// encodings every part of it went through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Value {
    pub level: Level,
    /// A bit per parameter by position; `THIS` for the object the method runs on.
    pub params: u64,
    /// `XSS`, `CARRIAGE_RETURN` and `LINE_FEED`: the value went through an encoder that makes it safe for the sinks
    /// of that kind.
    pub tags: u8,
    /// An object that `new` made and no call has added to since: FindSecBugs knows its exact class, and makes it unknown
    /// when some JDK methods take it that leave other arguments alone (`jdk::Row::spoils_new`).
    pub made: bool,
    /// Text that held a tag such as `<a>` in a constant, for POTENTIAL_XML_INJECTION (`markup`).
    pub markup: bool,
}

/// The tag of values encoded for HTML, JavaScript, XML or URLs: no XSS finding.
pub const XSS: u8 = 1;
/// The tag of values with carriage returns taken out.
pub const CARRIAGE_RETURN: u8 = 2;
/// The tag of values with line feeds taken out.
pub const LINE_FEED: u8 = 4;
/// Either line break taken out makes no response splitting finding; a log forging finding needs both taken out.
pub const CRLF: u8 = CARRIAGE_RETURN | LINE_FEED;

/// The tag of values encoded for a URL.
pub const URL: u8 = 8;

/// The bit of `Value::params` for `this`.
pub const THIS: u64 = 1 << 63;

impl Value {
    pub const SAFE: Value = Value {
        level: Level::Safe,
        params: 0,
        tags: 0,
        made: false,
        markup: false,
    };
    pub const UNKNOWN: Value = Value {
        level: Level::Unknown,
        params: 0,
        tags: 0,
        made: false,
        markup: false,
    };
    pub const TAINTED: Value = Value {
        level: Level::Tainted,
        params: 0,
        tags: 0,
        made: false,
        markup: false,
    };

    /// A value from no parameter that is safe anyway: it keeps no tags, and merging it changes no tags.
    fn plain(self) -> bool {
        self.level == Level::Safe && self.params == 0
    }

    /// The value with tags added; a plain safe value stays `SAFE`.
    pub fn tagged(self, tags: u8) -> Value {
        if self.plain() {
            Value {
                markup: self.markup,
                ..Value::SAFE
            }
        } else {
            Value {
                tags: self.tags | tags,
                ..self
            }
        }
    }

    /// Both values: the worse level, the parameters of either, and the tags both have.
    pub fn merge(self, other: Value) -> Value {
        let tags = if self.plain() {
            other.tags
        } else if other.plain() {
            self.tags
        } else {
            self.tags & other.tags
        };
        Value {
            level: self.level.max(other.level),
            params: self.params | other.params,
            tags,
            made: self.made && other.made,
            markup: match self.plain() && other.plain() {
                true => self.markup || other.markup,
                false => self.markup && other.markup,
            },
        }
    }

    /// The value at a call site of a method whose result or parameter is `self`, given what the call hands over.
    pub fn at(self, this: Value, arguments: &[Value]) -> Value {
        let mut found = Value {
            level: self.level,
            params: 0,
            tags: 0,
            made: false,
            markup: false,
        };
        if self.params & THIS != 0 {
            found = found.merge(this);
        }
        for (position, argument) in arguments.iter().enumerate().take(63) {
            if self.params & (1 << position) != 0 {
                found = found.merge(*argument);
            }
        }
        Value {
            markup: self.markup,
            ..found.tagged(self.tags)
        }
    }
}
