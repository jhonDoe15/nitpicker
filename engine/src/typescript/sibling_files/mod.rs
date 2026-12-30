//! The files of a workspace's other packages that a package's program takes in: the walk over their code, the module
//! names each file mentions, and which files those names connect to the package.
pub(crate) mod reach;
pub(crate) mod scans;
#[cfg(test)]
mod tests;
pub(crate) mod text;
pub(crate) mod walk;
