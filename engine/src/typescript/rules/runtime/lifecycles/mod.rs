//! What the lifecycle rules share: functions and classes around a node, the methods that run once per item, and the
//! close functions of a long-lived scope.
pub mod close;
pub mod owners;
pub mod per_item;
pub mod scopes;
