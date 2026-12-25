//! Where a wait takes its limit from: the request, the answer, a helper of the class, or nowhere.
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Above the half second a debug build needs on a busy machine, and far below what following every path would take.
const LIMIT: Duration = Duration::from_secs(5);

const HTTP: &str = "HttpWithoutTimeout";
const BLOCK: &str = "ReactorBlockWithoutTimeout";

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The `File.java:line` of each finding of one shipped rule in a folder, sorted.
fn found(rule: &str, folder: &Path, tag: &str) -> Vec<String> {
    let out = std::env::temp_dir().join(format!("nitpicker-time-limits-{tag}-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(folder)
        .args(["--rules", "_XPath", "--xpath-only", rule, "--xpath-rules"])
        .arg(tests().join("rules").join("all.json"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut places: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = Path::new(finding["file"].as_str().expect("file"))
                .file_name()
                .expect("name");
            format!("{}:{}", file.to_string_lossy(), finding["line"])
        })
        .collect();
    places.sort();
    places
}

fn in_fixture(rule: &str, fixture: &str) -> Vec<String> {
    found(
        rule,
        &tests().join("fixtures").join("own-rule-fp").join(fixture),
        fixture,
    )
}

/// Runs a rule over one generated class and checks that it answers in time.
fn in_time(rule: &str, tag: &str, source: &str) -> Vec<String> {
    let folder = std::env::temp_dir().join(format!("nitpicker-time-limits-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("Hard.java"), source).expect("source");
    let started = Instant::now();
    let places = found(rule, &folder, tag);
    let took = started.elapsed();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(took < LIMIT, "{tag}: {took:?}");
    places
}

fn http_class(members: &str) -> String {
    format!(
        "import java.net.URI; import java.net.http.*; import java.net.http.HttpResponse.BodyHandlers; \
         import java.time.Duration;\nclass Hard {{\nprivate final HttpClient http = HttpClient.newHttpClient();\n\
         {members}}}\n"
    )
}

/// The limit is found through a variable, a parameter of a private method, a helper of the class and a publisher made
/// from the answer. One open request among them keeps the client reported, and
/// a result kept after an open wait is not an answer handed back.
#[test]
fn a_limit_is_followed_to_the_request_that_is_sent() {
    let open = [
        "Open.java:12",
        "Open.java:19",
        "Open.java:31",
        "Open.java:36",
        "Open.java:42",
        "Open.java:42",
    ];
    let kept = [16, 22, 27, 34, 44, 57, 62]
        .map(|line| format!("Kept.java:{line}"))
        .to_vec();
    assert_eq!(
        in_fixture(HTTP, "http-limit-origins"),
        [kept, open.map(String::from).to_vec()].concat()
    );
}

/// A helper limits the wait only when each of its returns has the limit.
#[test]
fn a_blocking_wait_is_limited_by_a_helper_that_always_sets_the_limit() {
    assert_eq!(
        in_fixture(BLOCK, "block-limit-helpers"),
        ["Stock.java:31", "Stock.java:35", "Stock.java:41"]
    );
}

#[test]
fn forty_reassigned_requests_are_followed_in_time() {
    let mut body = String::from("String load(URI u, boolean c) throws Exception {\nHttpRequest r = null, q = r;\n");
    for _ in 0..40 {
        body.push_str("if (c) { r = c ? q : step(r); }\nif (c) { q = pick(r, q); }\nif (c) { r = q; }\n");
    }
    body.push_str("return http.send(r, BodyHandlers.ofString()).body(); }\n");
    body.push_str("HttpRequest step(HttpRequest r) { return r; }\n");
    body.push_str("HttpRequest pick(HttpRequest a, HttpRequest b) { return a; }\n");
    assert_eq!(in_time(HTTP, "reassigned", &http_class(&body)), ["Hard.java:3"]);
}

/// Forty requests that share one request variable and one answer variable, the last without a limit.
#[test]
fn one_request_and_one_answer_variable_used_again_are_followed_in_time() {
    let sent = "r = HttpRequest.newBuilder(u).build(); f = http.sendAsync(r, BodyHandlers.ofString());";
    let mut body = String::from(
        "void load(URI u) throws Exception {\nHttpRequest r; \
         java.util.concurrent.CompletableFuture<HttpResponse<String>> f;\n",
    );
    for _ in 0..39 {
        writeln!(body, "{sent} f.get(1, java.util.concurrent.TimeUnit.SECONDS);").expect("text");
    }
    writeln!(body, "{sent} f.join();\n}}").expect("text");
    assert_eq!(
        in_time(HTTP, "used-again", &http_class(&body)),
        ["Hard.java:3", "Hard.java:45"]
    );
}

#[test]
fn a_chain_of_two_hundred_private_helpers_is_followed_in_time() {
    let mut body = String::from(
        "String load(URI u) throws Exception { \
         return s0(HttpRequest.newBuilder(u).timeout(Duration.ofSeconds(1)).build()); }\n",
    );
    for at in 0..200 {
        let next = at + 1;
        writeln!(
            body,
            "private String s{at}(HttpRequest r) throws Exception {{ return r == null ? s{next}(r) : s{next}(r); }}"
        )
        .expect("text");
    }
    body.push_str("private String s200(HttpRequest r) throws Exception { return http.send(r, null).body(); }\n");
    assert_eq!(in_time(HTTP, "helpers", &http_class(&body)), ["Hard.java:3"]);
}

#[test]
fn long_publisher_chains_and_helpers_are_read_in_time() {
    let mut source = String::from(
        "import java.time.Duration; import reactor.core.publisher.Mono;\nabstract class Hard {\n\
         abstract Mono<String> x();\n",
    );
    for at in 0..200 {
        let next = at + 1;
        writeln!(
            source,
            "Mono<String> s{at}(boolean c) {{ if (c) return s{next}(c); return s{next}(!c); }}"
        )
        .expect("text");
    }
    source.push_str("Mono<String> s200(boolean c) { return x().timeout(Duration.ofSeconds(1)); }\n");
    source.push_str("void go(boolean c) {\nMono<String> m = s0(c);\n");
    source.push_str(&"if (c) { m = m.map(a -> a); }\n".repeat(40));
    writeln!(source, "x(){}.block();\n}}\n}}", ".map(a -> a)".repeat(200)).expect("text");
    let places = in_time(BLOCK, "publishers", &source);
    assert!(places.iter().all(|place| place == "Hard.java:247"), "{places:?}");
}
