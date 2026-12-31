//! Rules about tests.
use super::super::Words;

pub const WORDS: Words = &[
    ("no-fixed-port-in-tests", &[&["listen", "server"]]),
    (
        "no-uncleared-shared-mock",
        &[&["toHaveBeenCalled", "toBeCalled", "nthCalledWith", "mock"]],
    ),
    (
        "no-worker-state-in-concurrent-tests",
        &[&[
            "useFakeTimers",
            "setSystemTime",
            "spyOn",
            "stubGlobal",
            "stubEnv",
            "process",
            "mockImplementation",
            "mockReturnValue",
            "mockResolvedValue",
            "mockRejectedValue",
        ]],
    ),
    (
        "fake-timers-require-restore",
        &[&[
            "useFakeTimers",
            "enable",
            "install",
            "stubEnv",
            "process",
            "global",
            "window",
            "self",
            "Date",
            "Math",
            "Intl",
            "console",
            "navigator",
            "document",
            "localStorage",
            "sessionStorage",
        ]],
    ),
    (
        "bounded-container-teardown",
        &[&["stop"], &["afterAll", "afterEach"], &["container", "agent"]],
    ),
    ("container-pause-requires-finally-unpause", &[&["pause"]]),
    ("no-interval-polling-in-tests", &[&["setInterval"]]),
    (
        "no-internal-module-mocks",
        &[&["mock", "spy", "sinon", "testdouble", "quibble", "proxyquire"]],
    ),
    (
        "no-wait-for-with-fake-timers",
        &[&["waitFor"], &["useFakeTimers", "enable", "install"]],
    ),
    (
        "no-git-repository-per-test",
        &[&["child_process", "execa", "cross-spawn"], &["git"], &["init", "clone"]],
    ),
    (
        "no-external-executables-in-unit-tests",
        &[&["child_process", "execa", "cross-spawn"]],
    ),
    (
        "no-node-process-per-test",
        &[&["child_process", "execa", "cross-spawn"]],
    ),
    (
        "no-server-or-worker-per-test",
        &[&["server", "worker"], &["http", "net", "tls", "worker_threads"]],
    ),
    (
        "require-test-process-timeout",
        &[&["child_process"], &["spawnSync", "execSync", "execFileSync"]],
    ),
    ("no-float-equality-in-tests", &[&["expect", "assert", "chai", "vitest"]]),
    (
        "no-listing-order-in-assertions",
        &[
            &["readdir", "glob"],
            &["toEqual", "toStrictEqual", "deepEqual", "deepStrictEqual"],
        ],
    ),
    ("no-shared-temp-path-in-tests", &[&["tmp"]]),
    ("no-uninjectable-delay", &[&["setTimeout", "setInterval"], &["export"]]),
    ("no-unpinned-assertion", &[&["expect", "assert"]]),
    ("no-weak-assertion", &[&["expect", "assert"]]),
];
