fn in_macros(a: bool, b: bool) -> u8 {
    assert!(a && b || a);
    let v = vec![if a { 1 } else { 2 }];
    println!("{}", format!("{}", if b { 1 } else { 2 }));
    v[0]
}

fn grouped(a: bool, b: bool, c: bool) -> bool {
    (a && b) && c
}

fn let_else(value: Option<u8>) -> u8 {
    let Some(inner) = value else {
        return 0;
    };
    inner
}

#[cfg(all(test, not(windows)))]
fn only_in_tests() {}

#[cfg(any(test, feature = "test-utils"))]
fn also_outside_tests() {}

impl<T> Tr for <T as X>::Y {
    fn projected(&self) {}
    fn boxed(mut self: Box<Self>, by: u8) {}
}
