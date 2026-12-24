use crate::shapes::dropped;
use outside::prelude::*;

pub fn under_a_glob() {
    std::thread::spawn(purge); // start: thread
    tokio::spawn(purge()); // start: task
}

pub struct Db;

impl Db {
    pub fn new() -> Db {
        tokio::spawn(purge()); // start: task
        Db
    }

    pub fn reopen(&self) {
        self.flush_later(); // start: task
    }

    fn flush_later(&self) {
        tokio::spawn(purge()); // start: task
    }

    pub async fn lazy() {
        Self::new(); // start: task
    }
}

async fn purge() {}

pub fn constructs() {
    Db::new(); // start: task
}

pub async fn awaits_lazy() {
    Db::lazy().await; // start: task
}

pub fn forgets_lazy() {
    let _future = Db::lazy();
}

mod inner {
    pub fn go(depth: u32) {
        if depth > 0 {
            super::ping(depth - 1); // start: task
        }
    }
}

pub fn ping(depth: u32) {
    inner::go(depth); // start: task
    tokio::task::spawn(purge()); // start: task
}
