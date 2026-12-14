use super::*;

pub fn run() {
    AsyncMutex::new(crate::odd::Thing);
}

mod inner {
    use mystery::*;

    fn check() {
        Unknown::new();
        super::run();
    }
}
