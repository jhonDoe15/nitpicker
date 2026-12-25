//! The calls `Walker` knows: the ones that run a function once per element, on other threads, or later.
pub type Table = &'static [(&'static str, &'static [&'static str])];

const STREAM_STEPS: &[&str] = &[
    "map",
    "forEach",
    "forEachOrdered",
    "filter",
    "flatMap",
    "peek",
    "mapToObj",
    "mapToInt",
    "mapToLong",
    "mapToDouble",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "reduce",
    "takeWhile",
    "dropWhile",
    "mapMulti",
    "flatMapToInt",
    "flatMapToLong",
    "flatMapToDouble",
    "flatMapToObj",
    "iterate",
    "generate",
    "sorted",
    "min",
    "max",
    "collect",
];
const SEQUENCE_STEPS: &[&str] = &[
    "map",
    "mapNotNull",
    "mapIndexed",
    "mapIndexedNotNull",
    "filter",
    "filterNot",
    "filterIndexed",
    "flatMap",
    "flatMapIterable",
    "flatMapIndexedIterable",
    "flatMapIndexedSequence",
    "onEach",
    "onEachIndexed",
    "takeWhile",
    "dropWhile",
    "forEach",
    "distinctBy",
    "sortedWith",
    "scan",
    "scanIndexed",
    "runningFold",
    "runningFoldIndexed",
    "runningReduce",
    "runningReduceIndexed",
    "generateSequence",
    "zip",
    "zipWithNext",
    "windowed",
    "chunked",
];
const COLLECTORS: &[&str] = &[
    "toMap",
    "toConcurrentMap",
    "groupingBy",
    "groupingByConcurrent",
    "partitioningBy",
    "mapping",
    "flatMapping",
    "filtering",
    "reducing",
    "summingInt",
    "summingLong",
    "summingDouble",
    "averagingInt",
    "averagingLong",
    "averagingDouble",
    "summarizingInt",
    "summarizingLong",
    "summarizingDouble",
    "teeing",
    "toUnmodifiableMap",
];
const COMPARATORS: &[&str] = &[
    "comparing",
    "comparingInt",
    "comparingLong",
    "comparingDouble",
    "thenComparing",
    "thenComparingInt",
    "thenComparingLong",
    "thenComparingDouble",
];
const FLOW_STEPS: &[&str] = &[
    "onEach",
    "collectLatest",
    "collectIndexed",
    "mapLatest",
    "transformLatest",
    "flatMapConcat",
    "flatMapLatest",
    "flatMapMerge",
    "scan",
    "runningFold",
    "runningReduce",
    "transformWhile",
    "takeWhile",
    "dropWhile",
];
const SCHEDULES: &[&str] = &["schedule", "scheduleAtFixedRate", "scheduleWithFixedDelay"];

pub const ITERATING: Table = &[
    ("java/util/stream/BaseStream", STREAM_STEPS),
    ("java/util/stream/Collectors", COLLECTORS),
    ("java/util/Comparator", COMPARATORS),
    (
        "java/util/Arrays",
        &["setAll", "parallelSetAll", "sort", "parallelSort"],
    ),
    ("java/lang/Iterable", &["forEach"]),
    ("java/util/Map", &["forEach", "replaceAll"]),
    ("java/util/Iterator", &["forEachRemaining"]),
    ("java/util/Collection", &["removeIf"]),
    ("java/util/List", &["replaceAll", "sort"]),
    ("kotlin/sequences/SequencesKt", SEQUENCE_STEPS),
    ("kotlin/collections/CollectionsKt", &["sortedWith", "sortWith"]),
    (
        "kotlin/comparisons/ComparisonsKt",
        &["compareBy", "compareByDescending"],
    ),
    ("kotlinx/coroutines/flow/Flow", &["collect"]),
    ("kotlinx/coroutines/flow/FlowKt", FLOW_STEPS),
];
pub const PARALLEL: &[&str] = &["parallelSetAll", "parallelSort", "flatMapMerge"];
pub const ASYNC: Table = &[
    ("java/util/concurrent/CompletableFuture", &["supplyAsync", "runAsync"]),
    ("java/util/concurrent/Executor", &["execute"]),
    (
        "java/util/concurrent/ExecutorService",
        &["submit", "invokeAll", "invokeAny"],
    ),
    ("kotlinx/coroutines/BuildersKt", &["async", "launch"]),
    ("java/util/concurrent/StructuredTaskScope", &["fork"]),
];
pub const LATER: Table = &[
    ("java/lang/Thread", &["<init>", "startVirtualThread"]),
    ("java/lang/Thread$Builder", &["start", "unstarted"]),
    ("java/util/Timer", &["schedule", "scheduleAtFixedRate"]),
    ("java/util/concurrent/ScheduledExecutorService", SCHEDULES),
    ("org/springframework/scheduling/TaskScheduler", SCHEDULES),
];
pub const JOINS: &[&str] = &[
    "join",
    "get",
    "await",
    "awaitAll",
    "joinAll",
    "allOf",
    "anyOf",
    "invokeAll",
    "resultNow",
    "getNow",
];
pub const SYNCHRONIZATION: &str = "org/springframework/transaction/support/TransactionSynchronization";

/// `name.matches("(add|register|set)\\w*(Listener|Callback|Handler)|subscribe|addCallback")`.
pub fn listener(name: &str) -> bool {
    if name == "subscribe" || name == "addCallback" {
        return true;
    }
    let word = |text: &str| text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let starts = ["add", "register", "set"]
        .iter()
        .filter_map(|start| name.strip_prefix(start));
    let rests: Vec<&str> = starts.collect();
    let ends = |rest: &str, end: &&str| rest.strip_suffix(*end).is_some_and(word);
    rests
        .into_iter()
        .any(|rest| ["Listener", "Callback", "Handler"].iter().any(|end| ends(rest, end)))
}

#[cfg(test)]
mod tests {
    use super::listener;

    #[test]
    fn listener_names() {
        for name in [
            "addListener",
            "setOnClickListener",
            "registerCallback",
            "setHandler",
            "subscribe",
        ] {
            assert!(listener(name), "{name}");
        }
        let others = [
            "subscribeOn",
            "addListeners",
            "removeListener",
            "set-Handler",
            "addéListener",
            "Listener",
        ];
        for name in others {
            assert!(!listener(name), "{name}");
        }
    }
}

/// Whether a step of a pipeline makes all of it parallel or sequential, when it does either.
pub fn mode(step: &str) -> Option<bool> {
    match step {
        "parallelStream" | "parallel" => Some(true),
        "sequential" => Some(false),
        _ => None,
    }
}

/// What the steps after one do to the mode of the whole pipeline.
#[derive(Clone, Copy, PartialEq)]
pub enum After {
    /// Nothing sets it.
    Open,
    Parallel,
    Sequential,
    /// An iterator takes the elements one at a time, so a mode set after a step need not reach it.
    Pulled,
}

impl After {
    pub fn set(parallel: bool) -> After {
        if parallel { After::Parallel } else { After::Sequential }
    }

    /// The mode of several ways on.
    pub fn of(ways: &[After]) -> After {
        let known = [After::Sequential, After::Pulled]
            .into_iter()
            .find(|mode| ways.contains(mode));
        let parallel = !ways.is_empty() && ways.iter().all(|way| *way == After::Parallel);
        known.unwrap_or(if parallel { After::Parallel } else { After::Open })
    }
}

/// The steps that hand the elements to the caller's own loop.
pub fn after(step: &str) -> Option<After> {
    matches!(step, "iterator" | "spliterator").then_some(After::Pulled)
}
