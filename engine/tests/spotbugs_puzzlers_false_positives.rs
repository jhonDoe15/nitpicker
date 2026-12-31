//! Number puzzlers and unusual `equals` methods that depart from SpotBugs on purpose: each shape that is no longer
//! reported is paired with a twin that still is.
mod spotbugs_run;

fn marked(source: &str, marks: &[&str]) -> Vec<u64> {
    let lines = source.lines().enumerate();
    lines
        .filter(|(_, line)| marks.iter().any(|mark| line.ends_with(mark)))
        .map(|(at, _)| at as u64 + 1)
        .collect()
}

fn check(rule: &str, source: &str) {
    let files = [("e/Lab.java", source)];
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
fn a_value_that_is_never_negative_is_odd_when_the_rest_is_one() {
    check(
        "IM_BAD_CHECK_FOR_ODD",
        "package e;

class Lab {
  boolean length(String text) {
    return text.length() % 2 == 1; // exact
  }
  boolean difference(String text) {
    return (text.length() - 3) % 2 == 1; // kept
  }
  void counts(int end) {
    for (int at = 0; at < end; at++) {
      if (at % 2 == 1) { // exact
        System.out.println(at);
      }
    }
  }
  void countsDown(int start) {
    for (int at = start; at > -9; at--) {
      if (at % 2 == 1) { // kept
        System.out.println(at);
      }
    }
  }
}
",
    );
}

#[test]
fn a_whole_number_cut_to_a_byte_on_purpose() {
    check(
        "ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT",
        "package e;

class Lab {
  byte high(int value) {
    return (byte) (value >>> 5); // exact
  }
  byte half(byte value) {
    return (byte) (value >>> 1); // kept
  }
}
",
    );
}

#[test]
fn a_sum_in_parentheses_is_a_shift_by_the_sum() {
    check(
        "BSHIFT_WRONG_ADD_PRIORITY",
        "package e;

class Lab {
  int meant(int value, int by) {
    return value << (8 + by); // exact
  }
  int slipped(int value, int by) {
    return value << 8 + by; // kept
  }
}
",
    );
}

#[test]
fn the_sum_of_two_characters_fits_an_int() {
    check(
        "IM_AVERAGE_COMPUTATION_COULD_OVERFLOW",
        "package e;

class Lab {
  int letter(int[] table, char low, char high) {
    return table[(low + high) / 2]; // exact
  }
  int middle(int[] table, int low, int high) {
    return table[(low + high) / 2]; // kept
  }
}
",
    );
}

#[test]
fn the_compare_of_a_jdk_class_never_returns_the_smallest_int() {
    check(
        "RV_NEGATING_RESULT_OF_COMPARETO",
        "package e;

class Lab {
  int turns(String one, String two) {
    return -one.compareTo(two); // exact
  }
  int turnsAny(Comparable<String> one, String two) {
    return -one.compareTo(two); // kept
  }
}
",
    );
}

#[test]
fn can_equal_keeps_equals_symmetric() {
    check(
        "EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC",
        "package e;

class Lab {
  static class Shape {
    public boolean equals(Object other) {
      return other instanceof Shape && ((Shape) other).canEqual(this);
    }
    boolean canEqual(Object other) {
      return other instanceof Shape;
    }
  }
  static class Round extends Shape {
    public boolean equals(Object other) {
      return other instanceof Round && ((Round) other).canEqual(this); // exact
    }
    boolean canEqual(Object other) {
      return other instanceof Round;
    }
  }
  static class Square extends Shape {
    public boolean equals(Object other) {
      return other instanceof Square; // kept
    }
  }
}
",
    );
}

#[test]
fn an_equals_that_asks_a_helper_may_test_the_class_there() {
    check(
        "EQ_UNUSUAL",
        "package e;

class Lab {
  static class Asks {
    public boolean equals(Object other) {
      return sameClassAs(other); // exact
    }
    boolean sameClassAs(Object other) {
      return other != null && other.getClass() == getClass();
    }
  }
  static class Looks {
    int size;
    public boolean equals(Object other) {
      return other.hashCode() == size; // kept
    }
  }
  static class Prints {
    public boolean equals(Object other) {
      return String.valueOf(other).isEmpty(); // kept
    }
  }
}
",
    );
}

#[test]
fn an_equals_that_returns_false_on_a_failure_is_not_constant() {
    check(
        "EQ_ALWAYS_FALSE",
        "package e;

class Lab {
  static class Tries {
    Object value;
    public boolean equals(Object other) {
      try {
        return value.equals(((Tries) other).value);
      } catch (ClassCastException error) {
        return false; // exact
      }
    }
  }
  static class Picks {
    int kind;
    public boolean equals(Object other) {
      switch (kind) {
        case 1:
          return true;
        default:
          return false; // exact
      }
    }
  }
  static class Never {
    public boolean equals(Object other) {
      try {
        return false; // kept
      } catch (ClassCastException error) {
        return false; // kept
      }
    }
  }
}
",
    );
}

#[test]
fn a_utility_class_of_lombok_has_only_static_methods() {
    check(
        "ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD",
        "package e;

import lombok.experimental.UtilityClass;

@UtilityClass
class Lab {
  static int count;
  void add() {
    count++;
  }
  static class Counter {
    void add() {
      count = 1; // kept
    }
  }
}
",
    );
}

#[test]
fn a_bounded_random_number_is_never_negative_but_a_number_read_is() {
    check(
        "IM_BAD_CHECK_FOR_ODD",
        "package e;
class Lab {
    boolean random(java.util.Random random) { int k = random.nextInt(10); return k % 2 == 1; } // exact
    boolean scanner(java.util.Scanner in) { int k = in.nextInt(10); return k % 2 == 1; } // kept
    boolean larger(int x) { return Math.max(x, 0) % 2 == 1; } // exact
    boolean smaller(int x) { return Math.min(x, 0) % 2 == 1; } // kept
    boolean floor(int x) { return Math.floorMod(x, 8) % 2 == 1; } // exact
    boolean bits(int x) { return Integer.bitCount(x) % 2 == 1; } // exact
    boolean reversed(int x) { return Integer.reverse(x) % 2 == 1; } // kept
    boolean cleared(int x) { return (x >>> 1) % 2 == 1; } // exact
    boolean shifted(int x) { return (x >> 1) % 2 == 1; } // kept
}
",
    );
}

#[test]
fn a_test_before_rules_negative_numbers_out_on_every_way() {
    check(
        "IM_BAD_CHECK_FOR_ODD",
        "package e;
class Lab {
    void run() {}
    boolean left(int x) {
        if (x < 1) return false;
        return x % 2 == 1; // exact
    }
    boolean below(int x) {
        if (x > 9) return false;
        return x % 2 == 1; // kept
    }
    void end(int x) {
        try {
            if (x < 1) return;
            run();
        } finally {
            if (x % 2 == 1) run(); // kept
        }
    }
}
",
    );
}

#[test]
fn a_comparison_answered_by_the_project_may_return_the_smallest_int() {
    check(
        "RV_NEGATING_RESULT_OF_COMPARETO",
        "package e;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.Objects;
class Lab {
    int text(String a, String b) { return -a.compareTo(b); } // exact
    int handed(String a, String b, Comparator<String> by) { return -Objects.compare(a, b, by); } // kept
    int path(Path a, Path b) { return -a.compareTo(b); } // kept
    long wide(Lab a, Lab b) { long r = a.compareTo(b); return -r; }
    int compareTo(Lab other) { return 1; }
    int own(Lab a) { return -a.compareTo(this); } // kept
}
",
    );
}

#[test]
fn the_end_of_an_object_is_no_lazy_start() {
    check(
        "LI_LAZY_INIT_STATIC",
        "package e;
class Lab {
    private static Object thing;
    private static java.util.concurrent.ExecutorService pool;
    static synchronized void lock() {}
    static void stop() { if (thing != null) { thing.notifyAll(); thing = null; } } // exact
    static void start() { if (thing == null) { thing = new Object(); } } // kept
}
",
    );
}

#[test]
fn an_equals_that_asks_the_class_tests_it() {
    check(
        "EQ_UNUSUAL",
        "package e;
import java.util.Optional;
class Lab {
    int v;
    static class A { int v; public boolean equals(Object o) { return A.class.isInstance(o) && A.class.cast(o).v == v; } } // exact
    static class B { int v; public boolean equals(Object o) { return Optional.ofNullable(o).filter(B.class::isInstance).isPresent(); } } // exact
    static class C { int v; public boolean equals(Object o) { return o.hashCode() == v; } } // kept
}
",
    );
}
