//! Whether work does something slow before it looks a row up: it sleeps, waits for other work, or calls another
//! service. By then the short transaction that saved the row has nearly always committed, so the lookup is not
//! reported.
use super::super::values::Tracer;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::table::REMOTE;
use crate::java::effects::kinds::targets::Call;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const DEPTH: usize = 6;
const SLEEPS: &[(&str, &[&str])] = &[
    ("java/lang/Thread", &["sleep", "onSpinWait", "yield"]),
    ("java/util/concurrent/TimeUnit", &["sleep"]),
    ("java/util/concurrent/locks/LockSupport", &["parkNanos", "parkUntil"]),
    (
        "com/google/common/util/concurrent/Uninterruptibles",
        &["sleepUninterruptibly"],
    ),
];
const WAITS: &[(&str, &[&str])] = &[
    ("java/util/concurrent/Future", &["get", "join"]),
    (
        "java/util/concurrent/ExecutorService",
        &["invokeAll", "invokeAny", "awaitTermination", "close"],
    ),
    ("java/util/concurrent/CountDownLatch", &["await"]),
    ("java/util/concurrent/CyclicBarrier", &["await"]),
    (
        "java/util/concurrent/Phaser",
        &["arriveAndAwaitAdvance", "awaitAdvance"],
    ),
    ("java/util/concurrent/Semaphore", &["acquire"]),
    ("java/util/concurrent/BlockingQueue", &["take"]),
    ("java/util/concurrent/BlockingDeque", &["takeFirst", "takeLast"]),
    ("java/lang/Thread", &["join"]),
    ("java/lang/Object", &["wait"]),
    ("java/lang/Process", &["waitFor"]),
    ("reactor/core/publisher/Mono", &["block"]),
    ("reactor/core/publisher/Flux", &["blockFirst", "blockLast"]),
];
/// Libraries whose calls go to another service and that the table of effects has no kind for.
const SERVICES: &[&str] = &[
    "com/amazonaws/",
    "com/azure/",
    "com/cloudinary/",
    "com/google/cloud/",
    "com/google/firebase/",
    "com/stripe/",
    "dev/langchain4j/",
    "io/minio/",
    "jakarta/mail/Transport",
    "javax/mail/Transport",
    "org/springframework/ai/",
    "org/springframework/mail/",
];

fn sleeps(call: &Member) -> bool {
    SLEEPS
        .iter()
        .any(|(owner, names)| **owner == *call.owner && names.contains(&&*call.name))
}

pub struct Slow<'s, 'a> {
    tracer: &'s Tracer<'a>,
    kinds: &'s Summaries,
    known: RefCell<HashMap<(usize, bool), bool>>,
}

impl<'s, 'a> Slow<'s, 'a> {
    pub fn new(tracer: &'s Tracer<'a>, kinds: &'s Summaries) -> Slow<'s, 'a> {
        Slow {
            tracer,
            kinds,
            known: RefCell::default(),
        }
    }

    pub fn call(&self, site: &Call) -> bool {
        self.within(site, 0, false)
    }

    /// Whether the call only lets time pass, as the pause between two attempts does.
    pub fn pauses(&self, site: &Call) -> bool {
        self.within(site, 0, true)
    }

    fn within(&self, site: &Call, depth: usize, sleep: bool) -> bool {
        let (program, target) = (self.tracer.program, &site.target);
        let waits = |(owner, names): &(&str, &[&str])| {
            names.contains(&&*target.name) && program.index.is_subtype(&target.owner, owner)
        };
        let other = || {
            WAITS.iter().any(waits)
                || SERVICES.iter().any(|service| target.owner.starts_with(service))
                || self.kinds.at(program, site).contains(REMOTE)
        };
        let body = || self.tracer.body(&target.owner, target);
        sleeps(target) || !sleep && other() || body().is_some_and(|body| self.body(&body, depth + 1, sleep))
    }

    fn body(&self, flow: &Rc<MethodFlow>, depth: usize, sleep: bool) -> bool {
        if depth > DEPTH || !flow.analyzed() {
            return false;
        }
        let key = (flow.id, sleep);
        if let Some(known) = self.known.borrow().get(&key) {
            return *known;
        }
        self.known.borrow_mut().insert(key, false);
        let slow = (0..flow.len()).any(|index| {
            let target = flow.call(index).cloned();
            target.is_some_and(|target| {
                self.within(
                    &Call {
                        flow: flow.clone(),
                        index,
                        target,
                    },
                    depth,
                    sleep,
                )
            })
        });
        self.known.borrow_mut().insert(key, slow);
        slow
    }
}
