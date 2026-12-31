//! Per-thread unshared copies of compiled XPath rules, pooled across requests so worker threads of one module reuse
//! the copies prepared by an earlier module instead of cloning and dropping them on every unit.
use super::super::compiled::Compiled;
use super::Prepared;
use std::cell::RefCell;
use std::sync::Mutex;
#[cfg(test)]
use std::sync::atomic::Ordering;

pub struct Copies<'a> {
    prepared: &'a Prepared,
    worker: &'a WorkerCopies,
    overflow: &'a [(usize, Compiled)],
}

impl Copies<'_> {
    pub fn at(&self, at: usize) -> &Compiled {
        let entry = &self.prepared.entries[at];
        if self.prepared.epoch == self.worker.epoch
            && let Some(index) = entry.slot
            && let Some(compiled) = self.worker.slots.get(index).and_then(Option::as_ref)
        {
            return compiled;
        }
        self.overflow
            .iter()
            .find_map(|(position, compiled)| (*position == at).then_some(compiled))
            .expect("covered rule copy")
    }

    #[cfg(test)]
    pub(super) fn view<'a>(
        prepared: &'a Prepared,
        worker: &'a WorkerCopies,
        overflow: &'a [(usize, Compiled)],
    ) -> Copies<'a> {
        Copies {
            prepared,
            worker,
            overflow,
        }
    }
}

pub(super) struct WorkerCopies {
    epoch: u64,
    slots: Vec<Option<Compiled>>,
}

impl WorkerCopies {
    pub(super) fn empty() -> WorkerCopies {
        WorkerCopies {
            epoch: 0,
            slots: Vec::new(),
        }
    }

    pub(super) fn prepare(&mut self, prepared: &Prepared, covering: &[bool], overflow: &mut Vec<(usize, Compiled)>) {
        if prepared.epoch > self.epoch {
            self.slots.clear();
            self.epoch = prepared.epoch;
        }
        let same_epoch = prepared.epoch == self.epoch;
        for (at, (entry, &is_covered)) in prepared.entries.iter().zip(covering).enumerate() {
            if !is_covered {
                continue;
            }
            if same_epoch && let Some(index) = entry.slot {
                if self.slots.len() <= index {
                    self.slots.resize_with(index + 1, || None);
                }
                if self.slots[index].is_none() {
                    #[cfg(test)]
                    entry.rule.copies_made.fetch_add(1, Ordering::Relaxed);
                    self.slots[index] = Some(entry.rule.compiled.copy());
                }
            } else {
                #[cfg(test)]
                entry.rule.copies_made.fetch_add(1, Ordering::Relaxed);
                overflow.push((at, entry.rule.compiled.copy()));
            }
        }
    }
}

struct ThreadPoolCopy {
    copies: RefCell<Option<WorkerCopies>>,
}

impl Drop for ThreadPoolCopy {
    fn drop(&mut self) {
        if let Some(copies) = self.copies.get_mut().take() {
            return_idle(copies);
        }
    }
}

thread_local! {
    static WORKER: ThreadPoolCopy = const { ThreadPoolCopy { copies: RefCell::new(None) } };
}

static IDLE: Mutex<Vec<WorkerCopies>> = Mutex::new(Vec::new());

fn take_idle() -> WorkerCopies {
    IDLE.lock()
        .ok()
        .and_then(|mut idle| {
            let best = idle.iter().enumerate().max_by_key(|(_, kept)| kept.epoch)?.0;
            Some(idle.swap_remove(best))
        })
        .unwrap_or_else(WorkerCopies::empty)
}

pub(super) fn return_idle(copies: WorkerCopies) {
    if copies.slots.is_empty() {
        return;
    }
    let most = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let Ok(mut idle) = IDLE.lock() else {
        return;
    };
    if idle.iter().any(|kept| kept.epoch > copies.epoch) {
        return;
    }
    if idle.len() < most {
        idle.push(copies);
    } else if let Some(older) = idle.iter_mut().find(|kept| kept.epoch < copies.epoch) {
        *older = copies;
    }
}

/// Runs `work` with this thread's unshared copies of every rule `covering` selects.
pub(super) fn with_copies<R>(prepared: &Prepared, covering: &[bool], work: impl FnOnce(&Copies<'_>) -> R) -> R {
    let mut overflow = Vec::new();
    WORKER.with(|cell| {
        {
            let mut slot = cell.copies.borrow_mut();
            let worker = slot.get_or_insert_with(take_idle);
            worker.prepare(prepared, covering, &mut overflow);
        }
        let slot = cell.copies.borrow();
        let worker = slot.as_ref().expect("worker copies");
        let copies = Copies {
            prepared,
            worker,
            overflow: &overflow,
        };
        work(&copies)
    })
}

#[cfg(test)]
pub(super) fn idle_len() -> usize {
    IDLE.lock().map_or(0, |idle| idle.len())
}

#[cfg(test)]
pub(super) fn clear_idle() {
    if let Ok(mut idle) = IDLE.lock() {
        idle.clear();
    }
}
