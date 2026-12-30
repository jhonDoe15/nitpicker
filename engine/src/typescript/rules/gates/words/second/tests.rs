//! Rules about streams, banned syntax and test code.
use super::super::Words;

pub const WORDS: Words = &[
    (
        "no-pipe-dropping-errors",
        &[
            &["pipe"],
            &[
                "stream",
                "createGzip",
                "createGunzip",
                "createDeflate",
                "createInflate",
                "createUnzip",
                "createBrotli",
                "createHash",
                "createHmac",
                "createCipheriv",
                "createDecipheriv",
                "Readable",
                "Writable",
                "Transform",
                "PassThrough",
                "Duplex",
            ],
        ],
    ),
    ("no-default-export", &[&["default"]]),
    ("no-null", &[&["null"]]),
    ("no-promise-chain", &[&["then", "catch", "finally"]]),
    (
        "no-undefined-orm-filter",
        &[&["deleteMany", "updateMany"], &["after"], &["where"]],
    ),
    (
        "require-moved-tsconfig-type-roots",
        &[
            &["writeFile"],
            &["tmpdir", "mkdtemp"],
            &["tsconfig"],
            &["extends"],
            &["stringify"],
        ],
    ),
    (
        "require-staged-parent-node-modules",
        &[&["symlink", "cp", "copyFile"], &["tmpdir", "mkdtemp"], &["readdir"]],
    ),
    (
        "no-unstripped-remote-text",
        &[
            &["process", "node:", "require"],
            &["console", "log", "stdout", "stderr"],
            &[
                "fetch",
                "axios",
                "got",
                "ky",
                "needle",
                "superagent",
                "ws",
                "socket",
                "hot",
                "channel",
                "ipc",
                "conn",
            ],
        ],
    ),
    ("no-switched-off-tests", &[&["skip", "todo", "runIf"]]),
    ("no-unowned-async-assertion", &[&["expect", "assert", "should", "chai"]]),
    (
        "no-first-test-charged-setup",
        &[&["let", "var", "using"], &["??", "||", "if"]],
    ),
    (
        "no-fixed-sleep-synchronization",
        &[&["setTimeout", "sleep", "delay", "pause", "wait", "rejects"]],
    ),
    (
        "no-partial-output-assertion",
        &[
            &["expect", "assert"],
            &["contain", "match", "include", "partialDeep", "string"],
        ],
    ),
    (
        "no-mocking-subject-under-test",
        &[&["mock", "testdouble", "quibble", "proxyquire"]],
    ),
    (
        "no-real-time-random-or-network",
        &[&["Date", "random", "fetch", "WebSocket", "http", "net"]],
    ),
    (
        "no-wall-clock-bound-in-tests",
        &[&["Date", "performance"], &["expect", "assert", "ok", "isTrue"]],
    ),
    (
        "hermetic-git-in-tests",
        &[&["git"], &["child_process", "execa", "cross-spawn"]],
    ),
    ("no-test-retry", &[&["retry", "retries"]]),
    (
        "test-tsconfig-pins-lib-and-types",
        &[&["compilerOptions"], &["stringify"]],
    ),
];
