use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct Wanted {
    ended: AtomicBool,
    caller_gone: Mutex<Box<dyn Fn() -> bool + Send>>,
}

thread_local! {
    static WANTED: RefCell<Option<Arc<Wanted>>> = const { RefCell::new(None) };
}

impl Wanted {
    pub fn until(caller_gone: impl Fn() -> bool + Send + 'static) -> Arc<Wanted> {
        Arc::new(Wanted {
            ended: AtomicBool::new(false),
            caller_gone: Mutex::new(Box::new(caller_gone)),
        })
    }

    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }

    pub fn ask(&self) -> bool {
        let caller_gone = self
            .caller_gone
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !self.ended() && caller_gone() {
            self.ended.store(true, Ordering::Relaxed);
        }
        self.ended()
    }
}

pub fn enter(wanted: Arc<Wanted>) {
    WANTED.with(|current| *current.borrow_mut() = Some(wanted));
}

fn stop_when(ended: impl FnOnce(&Wanted) -> bool) {
    let wanted = WANTED.with(|current| current.borrow().clone());
    if wanted.is_some_and(|wanted| ended(&wanted)) {
        super::stop::stop(crate::cli::args::USAGE, "nitpicker-engine: the caller ended");
    }
}

pub fn before_file() {
    stop_when(Wanted::ended);
}

pub fn before_write() {
    stop_when(Wanted::ask);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_stops_at_the_next_write_once_its_caller_is_gone() {
        let gone = Arc::new(AtomicBool::new(false));
        let asked = gone.clone();
        let wanted = Wanted::until(move || asked.swap(false, Ordering::Relaxed));
        enter(wanted.clone());
        before_write();
        gone.store(true, Ordering::Relaxed);
        before_file();
        let stopped = super::super::stop::family(before_write).err().map(|stop| stop.line);
        assert_eq!(stopped.as_deref(), Some("nitpicker-engine: the caller ended"));
        assert!(wanted.ask() && super::super::stop::family(before_file).is_err());
    }
}
