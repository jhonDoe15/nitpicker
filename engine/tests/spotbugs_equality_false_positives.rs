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
  void plainAssertion(String one, Integer two) {
    assert !one.equals(two); // exact
  }
  void plainAssertionThatHolds(String one, Integer two) {
    assert one.equals(two); // kept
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
  static class Third { int at; public boolean equals(Object o) { return o instanceof Third k && k.at == at; } }
  static class Fourth { int at; public boolean equals(Object o) { return o instanceof Fourth k && k.at == at; } }
  void identity(IdentityHashMap<Object, String> all, Seen one) {
    all.put(one, \"\"); // exact
  }
  void identitySet(Third one) {
    Set<Object> all = Collections.newSetFromMap(new IdentityHashMap<>());
    all.add(one); // exact
  }
  void hashed(HashMap<Object, String> all, Kept one) {
    all.put(one, \"\"); // kept
  }
  void named(Fourth one) {
    Set<Object> notIdentityHash = new HashSet<>();
    notIdentityHash.add(one); // kept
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

#[test]
fn a_test_that_expects_a_collection_not_to_hold_a_value() {
    check(
        "GC_UNRELATED_TYPES",
        "package e;

import static org.junit.Assert.*;

import java.util.*;

class Lab {
  void last(List<Integer> all) {
    assertFalse(all.contains(\"x\"));
  }
  void withText(Map<Integer, String> all) {
    assertFalse(all.containsKey(\"x\"), \"unknown\"); // exact
  }
  void holds(List<Integer> all) {
    assertTrue(all.contains(\"x\")); // kept
  }
}
",
    );
}

#[test]
fn a_value_that_is_a_string_on_some_ways_only() {
    check(
        "EC_UNRELATED_TYPES",
        "package e;

class Lab {
  boolean either(boolean first, String one, Integer two) {
    Object value = first ? one : two;
    return value.equals(3);
  }
  boolean lastOne(Iterable<Object> all, Long wanted) {
    Object last = \"\";
    for (Object one : all) {
      if (last.equals(wanted)) return true;
      last = one;
    }
    return false;
  }
  boolean both(boolean first, String one, String two) {
    Object value = first ? one : two;
    return value.equals(3); // kept
  }
}
",
    );
}

/// SpotBugs reports some of these when it happened not to read the class that is of both types.
#[test]
fn types_that_a_class_of_the_jdk_joins() {
    check(
        "EC_UNRELATED_INTERFACES",
        "package e;

import java.util.*;

class Lab {
  boolean linkedList(List<String> one, Deque<String> two) {
    return one.equals(two);
  }
  boolean serializable(java.io.Serializable one, List<String> two) {
    return one.equals(two);
  }
  boolean apart(List<String> one, Set<String> two) {
    return one.equals(two); // kept
  }
}
",
    );
}
