//! Rule concepts that hold in more than one language, written once. Each language answers the questions of `Syntax`
//! about its own parse and gives a table of its API names; the concept decides which calls to report.
pub mod host_port;
pub mod newline_split;

pub struct Call<N> {
    pub node: N,
    pub receiver: N,
    pub method: String,
    pub arguments: Vec<N>,
}

pub trait Syntax {
    type Node: Copy;

    /// The calls made on a receiver, in the order they are reported.
    fn calls(&self) -> Vec<Call<Self::Node>>;
    fn call(&self, node: Self::Node) -> Option<Call<Self::Node>>;
    fn variable(&self, node: Self::Node) -> Option<String>;
    /// The method of a call without arguments, written with or without a receiver.
    fn getter(&self, node: Self::Node) -> Option<String>;
    /// The name a member read reads, computed with a constant included.
    fn member(&self, node: Self::Node) -> Option<(Option<Self::Node>, String)>;
    /// The owner and name of a member read written with a dot.
    fn property(&self, node: Self::Node) -> Option<(Self::Node, String)>;
    /// The expression under the wrappers that do not change its value.
    fn unwrap(&self, node: Self::Node) -> Self::Node;
    /// The value behind a constant.
    fn resolve(&self, node: Self::Node) -> Option<Self::Node>;
    /// The other values a local may hold.
    fn bindings(&self, node: Self::Node) -> Vec<Self::Node>;
    /// The text of a string literal as the language's rules compare it.
    fn literal(&self, node: Self::Node) -> Option<String>;
    /// The text of a string literal or of a constant that holds one.
    fn constant(&self, node: Self::Node) -> Option<String>;
    /// Whether the node is a pattern that matches one newline and nothing else.
    fn newline_pattern(&self, node: Self::Node) -> bool;
    /// The method of a call that may read a header, with the header names written in it.
    fn header_call(&self, node: Self::Node) -> Option<(String, Vec<String>)>;
    fn same(&self, first: Self::Node, second: Self::Node) -> bool;
    fn reads_file(&self, node: Self::Node) -> bool;
    /// The text that a step such as trimming was taken from.
    fn text_step(&self, node: Self::Node) -> Option<Self::Node>;
    /// Whether the code unit around the node shows that it already handles the case.
    fn unit_mentions(&self, node: Self::Node, aware: &regex::Regex) -> bool;
}
