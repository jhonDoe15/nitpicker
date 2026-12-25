//! Security detectors that depart from FindSecBugs on purpose: each shape that is no longer reported is paired with
//! a twin that still is.
use std::process::Command;

fn lines(rule: &str, source: &str, flags: &[&str]) -> Vec<u64> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-security-{run}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e/Lab.java"), source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some(rule))
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The lines of the source that end in the mark.
fn marked(source: &str, mark: &str) -> Vec<u64> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.ends_with(mark))
        .map(|(at, _)| at as u64 + 1)
        .collect()
}

fn check(rule: &str, source: &str) {
    assert_eq!(lines(rule, source, &[]), marked(source, "// kept"), "hardened");
    let mut exact = [marked(source, "// kept"), marked(source, "// exact")].concat();
    exact.sort_unstable();
    assert_eq!(lines(rule, source, &["--spotbugs-exact"]), exact, "exact");
}

#[test]
fn a_rethrow_of_the_caught_exception_is_not_throwing_runtime_exception() {
    check(
        "THROWS_METHOD_THROWS_RUNTIMEEXCEPTION",
        "package e;

class Lab {
  int rethrows() {
    try {
      return Integer.parseInt(\"1\");
    } catch (RuntimeException failure) {
      System.out.println(1);
      throw failure; // exact
    }
  }

  void creates() {
    throw new RuntimeException(\"x\"); // kept
  }

  void replaces() {
    try {
      creates();
    } catch (RuntimeException failure) {
      failure = new RuntimeException(failure);
      throw failure; // kept
    }
  }

  void passesOn(RuntimeException given) {
    throw given; // kept
  }
}
",
    );
}

#[test]
fn a_random_that_only_picks_a_server_or_a_sample_is_not_reported() {
    check(
        "PREDICTABLE_RANDOM",
        "package e;

import java.util.List;
import java.util.Random;
import java.util.concurrent.ThreadLocalRandom;

class SessionRouter {
  private final Random random = new Random(); // exact

  String pick(List<String> servers) {
    return servers.get(random.nextInt(servers.size()));
  }

  String pickByIndex(String[] nodes) {
    int index = ThreadLocalRandom.current().nextInt(nodes.length); // exact
    return nodes[index];
  }

  boolean sampledSession(double sampleRate) {
    return new Random().nextDouble() < sampleRate; // exact
  }

  private Random held;

  String pickAssigned(List<String> liveServers) {
    held = new Random(); // exact
    return liveServers.get(Math.abs(held.nextInt()) % liveServers.size());
  }

  String pickByFraction(List<String> servers) {
    return servers.get((int) (Math.random() * servers.size())); // exact
  }

  String sessionKeyFromAlphabet(char[] instanceAlphabet) {
    return \"\" + instanceAlphabet[new Random().nextInt(62)]; // kept
  }

  String sessionSecret(List<String> serverSecrets) {
    return serverSecrets.get(new Random().nextInt(serverSecrets.size())); // kept
  }

  static class Held {
    private final Random shared = new Random(); // kept
    String pick(List<String> servers) {
      return servers.get(shared.nextInt(servers.size()));
    }
  }

  String sessionToken(Held other) {
    return \"\" + other.shared.nextLong();
  }

  String sessionId() {
    return Long.toHexString(new Random().nextLong()); // kept
  }

  String sessionPassword(List<String> words) {
    Random mine = new Random(); // kept
    return words.get(mine.nextInt(words.size()));
  }

  String sessionNode(List<String> nodes) {
    Random both = new Random(); // kept
    String node = nodes.get(both.nextInt(nodes.size()));
    return node + both.nextLong();
  }
}
",
    );
}

#[test]
fn a_digest_compared_with_a_published_value_needs_no_constant_time() {
    check(
        "UNSAFE_HASH_EQUALS",
        "package e;

class Lab {
  record Manifest(String sha256) {}
  record Stored(String passwordHash) {}

  boolean published(String fileHash, Manifest manifest) {
    return fileHash.equals(manifest.sha256()); // exact
  }

  boolean publishedThroughLocal(String fileHash, Manifest manifest) {
    String expected = manifest.sha256();
    return fileHash.equals(expected); // exact
  }

  boolean secret(String hash, Stored stored) {
    return hash.equals(stored.passwordHash()); // kept
  }

  boolean secretInMetadata(String tokenHash, Manifest userMetadata) {
    return tokenHash.equals(userMetadata.sha256()); // kept
  }

  boolean secretNames(String apiTokenHash, Manifest metadata) {
    String given = metadata.sha256();
    return apiTokenHash.equals(given); // kept
  }

  boolean plural(String hash, Manifest metadata) {
    return hash.equals(metadata.secrets()); // kept
  }

  boolean verifyPassword(String hash, Manifest metadata) {
    return hash.equals(metadata.sha256()); // kept
  }

  boolean lookedUp(String hash, Manifest metadataRepository) {
    return hash.equals(metadataRepository.sha256()); // kept
  }

  boolean unknownSource(String hash, String expected) {
    return hash.equals(expected); // kept
  }
}
",
    );
}
