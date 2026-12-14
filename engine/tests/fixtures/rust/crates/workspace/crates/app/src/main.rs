mod jobs;
#[path = "elsewhere/odd.rs"]
mod odd;

use futures03::prelude::*;
use std::io::prelude::*;
use tokio::sync::Mutex as AsyncMutex;

fn take(_input: impl Stream, _output: impl Write) {}

fn main() {
    let lock = AsyncMutex::new(0);
    let ready = futures03::future::ready(lock);
    core_lib::sync::Shared::new(ready);
    core_lib::reexported::nap(std::time::Duration::ZERO);
    std::thread::sleep(std::time::Duration::ZERO);
    let items = Vec::new();
    odd::Thing::make(items);
    jobs::run();
    let sleep = || ();
    sleep();
}
