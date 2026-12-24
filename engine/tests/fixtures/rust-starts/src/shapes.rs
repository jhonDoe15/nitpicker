use std::process::Command;
use std::thread;
use tokio::runtime::Handle;
use tokio::task::{self, JoinSet};

async fn work() {}
fn job() {}

pub struct Keeper {
    handle: Option<tokio::task::JoinHandle<()>>,
    list: Vec<thread::JoinHandle<()>>,
}

impl Keeper {
    pub fn start(&mut self) {
        self.handle = Some(tokio::spawn(work()));
        self.list.push(thread::spawn(job));
    }

    pub fn restart(&mut self) {
        self.handle.replace(tokio::spawn(work()));
    }

    pub fn store(&mut self, slots: &mut [Option<thread::JoinHandle<()>>]) {
        self.stored = thread::spawn(job); // start: thread kept
    }
}

pub fn dropped(flag: bool) {
    tokio::spawn(work()); // start: task
    let _ = tokio::spawn(work()); // start: task
    let unused = task::spawn(work()); // start: task
    drop(thread::spawn(job)); // start: thread
    let gone = thread::spawn(job); // start: thread
    drop(gone);
    let polled = tokio::task::spawn_blocking(job); // start: blocking
    if polled.is_finished() {}
    thread::Builder::new().name("x".into()).spawn(job).expect("spawned"); // start: thread
    Handle::current().spawn(work()); // start: task
    let runtime = Handle::current();
    runtime.spawn(work()); // start: task
    rayon::spawn(job); // start: pool
    if flag {
        tokio::spawn(async move { work().await }); // start: task
    }
    let stopped = tokio::spawn(work()); // start: task kept
    stopped.abort();
    let builder = std::thread::Builder::new();
    builder.spawn(job).unwrap(); // start: thread
}

pub async fn handed(handles: &mut Vec<tokio::task::JoinHandle<()>>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(work()).await.ok();
    thread::spawn(job).join().ok();
    let later = tokio::spawn(work());
    later.await.ok();
    let joined = thread::spawn(job);
    joined.join().ok();
    handles.push(tokio::spawn(work()));
    let both = (tokio::spawn(work()), 1);
    let mut set = JoinSet::new();
    set.spawn(work());
    thread::scope(|scope| {
        scope.spawn(job);
    });
    Command::new("ls").spawn().ok();
    tokio::spawn(work())
}

pub fn iterated(ids: &[u32]) {
    ids.iter().for_each(|_| {
        tokio::spawn(work()); // start: task
    });
}

pub fn declared_not_run() -> impl Fn() {
    move || {
        tokio::spawn(work()); // start: task
    }
}

pub fn calls_declarer() {
    declared_not_run();
}
