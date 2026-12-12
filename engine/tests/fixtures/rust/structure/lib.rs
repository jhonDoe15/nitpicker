pub fn plain(a: u32, b: u32) -> u32 {
    a + b
}

fn branches(x: i32, flag: bool) -> i32 {
    if x > 0 && flag {
        for i in 0..x {
            if i % 2 == 0 {
                return i;
            }
        }
        0
    } else if x < 0 {
        match x {
            -1 => 1,
            v if v < -10 => 2,
            _ => 3,
        }
    } else {
        let f = |y: i32| if y > 1 { y } else { 0 };
        f(x)
    }
}

struct Cache<T> {
    items: Vec<T>,
}

impl<T: Clone> Cache<T> {
    pub fn get(&self, index: usize) -> Option<T> {
        self.items.get(index).cloned()
    }
}

trait Named {
    fn name(&self) -> String {
        String::from("x")
    }
}

mod inner {
    pub fn outer() -> u8 {
        fn helper() -> u8 {
            1
        }
        helper()
    }
}

fn labelled() {
    'outer: loop {
        loop {
            break 'outer;
        }
    }
}

macro_rules! twice {
    ($e:expr) => {
        if $e { 2 } else { 1 }
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::plain(1, 2), 3);
    }
}

#[cfg(test)]
mod checks;
