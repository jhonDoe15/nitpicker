#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub file: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug)]
pub struct Lent {
    pub path: Option<String>,
    pub name: String,
    pub position: usize,
    pub count: usize,
}

#[derive(Clone, Debug)]
pub enum Act {
    Run { writes: bool },
    Lent(Lent),
    Opaque,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Passed,
    Stopped,
    Dropped,
    Told,
    Unclear,
}

#[derive(Clone, Debug, Default)]
pub struct Reach {
    pub commit: Option<Place>,
    pub returns: bool,
    pub unless: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Statement {
    pub place: Place,
    pub act: Act,
    pub fate: Fate,
    pub ignored: bool,
    pub failed: Reach,
    pub worked: Reach,
    pub others: Vec<usize>,
    pub passes: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Transaction {
    pub function: String,
    pub name: Option<String>,
    pub savepoint: String,
    pub lent_to: Option<(Place, usize)>,
    pub statements: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub struct Helper {
    pub place: Place,
    pub path: Option<String>,
    pub name: String,
    pub parameter: String,
    pub position: usize,
    pub count: usize,
    pub gives_result: bool,
    pub statements: Vec<Statement>,
}

#[derive(Debug, Default)]
pub struct Facts {
    pub transactions: Vec<Transaction>,
    pub helpers: Vec<Helper>,
}
