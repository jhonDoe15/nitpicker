//! `java.util.concurrent` types that coordinate their users (#4235): a copy of one would coordinate nothing.
use crate::java::types::index::TypeIndex;
use crate::java::types::model::Type;

const PACKAGES: &[&str] = &["java.util.concurrent.atomic.", "java.util.concurrent.locks."];
const TYPES: &[&str] = &[
    "java.util.concurrent.BlockingQueue",
    "java.util.concurrent.ConcurrentLinkedQueue",
    "java.util.concurrent.ConcurrentLinkedDeque",
    "java.util.concurrent.CountDownLatch",
    "java.util.concurrent.CyclicBarrier",
    "java.util.concurrent.Executor",
    "java.util.concurrent.Exchanger",
    "java.util.concurrent.Phaser",
    "java.util.concurrent.Semaphore",
];

pub fn coordination(index: &TypeIndex, kind: &Type) -> bool {
    let Type::Class(name, _) = kind else { return false };
    PACKAGES.iter().any(|package| name.starts_with(package))
        || TYPES.iter().any(|shared| index.is_subtype(name, shared))
}
