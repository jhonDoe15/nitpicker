use super::derive::HandwrittenDerive;
use crate::rust::rules::lines;

const DERIVED: &str = r#"
use std::hash::{Hash, Hasher};
pub struct Point { x: i32, y: String }
impl Clone for Point {
    fn clone(&self) -> Self {
        Self { x: self.x, y: self.y.clone() }
    }
}
impl PartialEq for Point {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && other.y == self.y
    }
}
impl Hash for Point {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.hash(state);
        Hash::hash(&self.y, state);
    }
}
pub struct Id(u32, u32);
impl Clone for Id {
    #[inline]
    fn clone(&self) -> Id {
        Id(Clone::clone(&self.0), self.1)
    }
}
impl Copy for Id {}
impl std::cmp::PartialEq for Id {
    fn eq(&self, rhs: &Self) -> bool { self.0 == rhs.0 && self.1 == rhs.1 }
}
"#;

const OWN: &str = r#"
use std::hash::{Hash, Hasher};
use crate::traits::PartialEq as Same;
pub struct Point { x: i32, y: i32 }
impl Clone for Point {
    fn clone(&self) -> Self {
        Self { x: self.x, y: 0 }
    }
}
impl PartialEq for Point {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x
    }
}
impl Hash for Point {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.hash(state);
        self.y.hash(state);
    }
}
pub struct Order { a: u8, b: u8 }
impl Hash for Order {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.b.hash(state);
        self.a.hash(state);
    }
}
pub struct Wrap<T> { inner: T }
impl<T: Clone> Clone for Wrap<T> {
    fn clone(&self) -> Self { Self { inner: self.inner.clone() } }
}
pub struct Far { a: u8 }
mod other {
    impl Clone for super::Far {
        fn clone(&self) -> Self { Self { a: self.a } }
    }
}
pub struct Gated { a: u8, #[cfg(unix)] b: u8 }
impl Clone for Gated {
    fn clone(&self) -> Self { Self { a: self.a } }
}
pub struct Shout { a: u8 }
impl Clone for Shout {
    fn clone(&self) -> Self {
        log();
        Self { a: self.a }
    }
}
pub struct Refill { a: u8 }
impl Clone for Refill {
    fn clone(&self) -> Self { Self { a: self.a } }
    fn clone_from(&mut self, source: &Self) { self.a = source.a; }
}
pub struct Boxed { a: Box<dyn Fn()> }
impl PartialEq for Boxed {
    fn eq(&self, other: &Self) -> bool { self.a == other.a }
}
pub struct Renamed { a: u8 }
impl Same for Renamed {
    fn eq(&self, other: &Self) -> bool { self.a == other.a }
}
#[repr(C, packed)]
pub struct Packed { a: u8 }
impl Copy for Packed {}
#[pin_project]
pub struct Macroed { a: u8 }
impl Clone for Macroed {
    fn clone(&self) -> Self { Self { a: self.a } }
}
pub struct Scratch { a: u8 }
impl Copy for Scratch {}
impl Clone for Scratch {
    fn clone(&self) -> Self { Scratch { a: 0 } }
}
#[derive(Copy)]
pub struct Small { a: u8 }
impl Clone for Small {
    fn clone(&self) -> Self { Small { a: self.a } }
}
pub struct Loose { a: u8 }
impl PartialEq<Self> for Loose {
    fn eq(&self, _: &Self) -> bool { true }
}
impl Hash for Loose {
    fn hash<H: Hasher>(&self, state: &mut H) { self.a.hash(state); }
}
pub struct Elsewhere { a: u8 }
impl Hash for Elsewhere {
    fn hash<H: Hasher>(&self, state: &mut H) { self.a.hash(state); }
}
impl Copy for Elsewhere {}
pub struct Cheap { big: String, id: u8 }
impl PartialEq for Cheap {
    fn eq(&self, other: &Self) -> bool { self.id == other.id && self.big == other.big }
}
pub struct Aliased { shape: AnyShape }
impl PartialEq for Aliased {
    fn eq(&self, other: &Self) -> bool { &self.shape == &other.shape }
}
pub struct Counter(u32);
impl Counter {
    pub fn clone(&self) -> Self { Counter(0) }
    pub fn hash<H>(&self, _: &mut H) {}
}
#[derive(PartialEq)]
pub struct Counted { c: Counter }
impl Clone for Counted {
    fn clone(&self) -> Self { Self { c: self.c.clone() } }
}
impl Hash for Counted {
    fn hash<H: Hasher>(&self, state: &mut H) { self.c.hash(state); }
}
pub struct Versus { a: u8 }
impl PartialEq<u8> for Versus {
    fn eq(&self, other: &u8) -> bool { self.a == *other }
}
"#;

#[test]
fn an_impl_that_derive_gives_is_reported() {
    assert_eq!(lines(&HandwrittenDerive, "src/a.rs", DERIVED), vec![4, 9, 14, 27, 28]);
}

#[test]
fn an_impl_that_does_anything_else_is_left_alone() {
    assert_eq!(lines(&HandwrittenDerive, "src/a.rs", OWN), Vec::<usize>::new());
}

const NESTED: &str = r#"
use std::{hash::{Hash as Digest, /* { */ Hasher}, fmt::{self}};
use {core::clone::Clone, crate::{traits::{Copy}, other::*}};
#[derive(PartialEq, Eq)]
pub struct A(u32);
impl Digest for A {
    fn hash<H: Hasher>(&self, state: &mut H) { self.0.hash(state); }
}
#[derive(PartialEq, Eq)]
pub struct B(u32);
impl Hash for B {
    fn hash<H: Hasher>(&self, state: &mut H) { self.0.hash(state); }
}
impl Clone for B {
    fn clone(&self) -> Self { B(self.0) }
}
#[derive(Clone)]
pub struct C(u32);
impl Copy for C {}
"#;

#[test]
fn a_trait_is_known_through_a_nested_use_list() {
    let plain = NESTED
        .replace("Hash as Digest", "Hash")
        .replace("impl Digest", "impl Hash");
    assert_eq!(lines(&HandwrittenDerive, "src/a.rs", &plain), vec![6, 11, 14]);
    assert_eq!(lines(&HandwrittenDerive, "src/a.rs", NESTED), vec![14]);
}
