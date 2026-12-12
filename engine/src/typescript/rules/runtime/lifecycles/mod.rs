//! What the lifecycle rules share: functions and classes around a node, the methods that run once per item, and the
//! close functions of a long-lived scope. Ported from the `shared` and `scope` folders of the ESLint plugin's
//! lifecycle rules.
pub mod close;
pub mod owners;
pub mod per_item;
pub mod scopes;
