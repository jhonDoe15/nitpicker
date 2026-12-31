use rustc_hash::FxHashSet;
use std::sync::LazyLock;

const BUILTIN_MODULES: &str = "_http_agent _http_client _http_common _http_incoming _http_outgoing _http_server \
_stream_duplex _stream_passthrough _stream_readable _stream_transform _stream_wrap _stream_writable _tls_common \
_tls_wrap assert assert/strict async_hooks buffer child_process cluster \
console constants crypto dgram diagnostics_channel dns dns/promises domain events fs fs/promises http http2 https \
inspector inspector/promises module net os path path/posix path/win32 perf_hooks process punycode querystring readline \
readline/promises repl stream stream/consumers stream/promises stream/web string_decoder sys timers \
timers/promises tls trace_events tty url util util/types v8 vm wasi worker_threads zlib";

const SCHEME_ONLY: [&str; 4] = ["sea", "sqlite", "test", "test/reporters"];

/// Every import of every file is looked up here, most of them more than once.
static LISTED: LazyLock<FxHashSet<&str>> = LazyLock::new(|| BUILTIN_MODULES.split(' ').collect());

/// `isBuiltin` of `node:module`.
pub fn is_builtin(specifier: &str) -> bool {
    let listed = |name: &str| LISTED.contains(name);
    match specifier.strip_prefix("node:") {
        Some(rest) => listed(rest) || SCHEME_ONLY.contains(&rest),
        None => listed(specifier),
    }
}
