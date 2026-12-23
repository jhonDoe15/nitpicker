//! What the hardened exposure patterns know beyond SpotBugs: the handles that are passed around to be shared, and
//! whether any construction of a record hands it an object its caller still holds.
mod fresh;
mod handles;
mod records;

pub use handles::coordination;
pub use records::{Component, Records, defer, gather};
