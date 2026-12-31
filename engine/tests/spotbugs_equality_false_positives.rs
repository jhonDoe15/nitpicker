//! `equals` calls and collections that depart from SpotBugs on purpose: each shape that is no longer reported is
//! paired with a twin that still is.
mod spotbugs_run;

fn marked(source: &str, marks: &[&str]) -> Vec<u64> {
    let lines = source.lines().enumerate();
    lines
        .filter(|(_, line)| marks.iter().any(|mark| line.ends_with(mark)))
        .map(|(at, _)| at as u64 + 1)
        .collect()
}

const ASSERTIONS: &str = "package org.junit;

public class Assert {
  public static void assertTrue(boolean value) {}
  public static void assertFalse(boolean value, String text) {}
  public static void assertEquals(Object expected, Object actual) {}
}
";

fn check(rule: &str, source: &str) {
    let files = [("e/Lab.java", source), ("org/junit/Assert.java", ASSERTIONS)];
    let kept = spotbugs_run::at("Lab.java", &marked(source, &["// kept"]));
    assert_eq!(spotbugs_run::lines(rule, &files), kept, "hardened");
    let exact = spotbugs_run::at("Lab.java", &marked(source, &["// kept", "// exact"]));
    assert_eq!(
        spotbugs_run::lines_with(rule, &files, &["--spotbugs-exact"]),
        exact,
        "exact"
    );
}

#[test]
fn a_test_that_expects_two_types_to_differ() {
    check(
        "EC_UNRELATED_TYPES",
        "package e;

import static org.junit.Assert.*;

class Lab {
  void notTrue(String one, Integer two) {
    assertTrue(!one.equals(two)); // exact
  }
  void falseWithText(String one, Integer two) {
    assertFalse(one.equals(two), \"differ\"); // exact
  }
  void comparedWithFalse(String one, Integer two) {
    assertEquals(false, one.equals(two)); // exact
  }
  void expectedToHold(String one, Integer two) {
    assertTrue(one.equals(two)); // kept
  }
  void comparedWithTrue(String one, Integer two) {
    assertEquals(true, one.equals(two)); // kept
  }
  boolean notAsserted(String one, Integer two) {
    return !one.equals(two); // kept
  }
}
",
    );
}

#[test]
fn a_collection_of_anything_above_a_type_may_hold_more() {
    check(
        "GC_UNRELATED_TYPES",
        "package e;

import java.util.List;
import java.util.Map;

class Lab {
  boolean above(List<? super Integer> all, String one) {
    return all.contains(one); // exact
  }
  String keyed(Map<? super Integer, String> all, String one) {
    return all.get(one); // exact
  }
  boolean itself(List<? super Integer> all, Integer one) {
    return all.contains(one);
  }
  boolean below(List<? extends Integer> all, String one) {
    return all.contains(one); // kept
  }
  boolean plain(List<Integer> all, String one) {
    return all.contains(one); // kept
  }
}
",
    );
}

#[test]
fn an_identity_map_never_asks_for_a_hash() {
    check(
        "HE_USE_OF_UNHASHABLE_CLASS",
        "package e;

import java.util.*;

class Lab {
  static class Seen { int at; public boolean equals(Object o) { return o instanceof Seen s && s.at == at; } }
  static class Kept { int at; public boolean equals(Object o) { return o instanceof Kept k && k.at == at; } }
  void identity(IdentityHashMap<Object, String> all, Seen one) {
    all.put(one, \"\"); // exact
  }
  void hashed(HashMap<Object, String> all, Kept one) {
    all.put(one, \"\"); // kept
  }
}
",
    );
}

/// Known upstream bug: SpotBugs fails on the whole class at an array of a primitive asked for in a collection of
/// other arrays, so it misses the finding of the other method. The engine only leaves out the call it fails on.
#[test]
fn an_array_of_a_primitive_does_not_hide_the_rest_of_the_class() {
    check(
        "GC_UNRELATED_TYPES",
        "package e;

import java.util.List;

class Lab {
  boolean arrays(List<int[]> all, long[] one) {
    return all.contains(one);
  }
  boolean other(List<Integer> all, String one) {
    return all.contains(one); // kept
  }
}
",
    );
}
