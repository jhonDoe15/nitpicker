//! javac's inference (JLS 18) for a resolver that reads members as declared: one set of bounds for a generic call and
//! every call, lambda and method reference nested in it. Whatever it cannot model leaves the question unanswered.
use crate::java::types::model::Type;
use rustc_hash::{FxHashMap, FxHashSet};

mod bounds;
mod functions;
mod poly;
mod resolve;
mod root;

/// What solving has told about the calls and lambdas of a file.
#[derive(Default)]
pub struct Solved {
    /// The type of each generic call solved.
    pub calls: FxHashMap<usize, Type>,
    /// The parameter types of each implicitly typed lambda solved.
    pub lambdas: FxHashMap<usize, Vec<Type>>,
    /// Roots solved or being solved, so that none is solved twice or from within itself.
    pub roots: FxHashSet<usize>,
}
