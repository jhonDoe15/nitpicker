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
        self.y == other.y && other.x == self.x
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
