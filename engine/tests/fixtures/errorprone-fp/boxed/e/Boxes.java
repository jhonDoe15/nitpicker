package e;

import java.util.List;
import java.util.stream.Stream;

class Boxes {
  static class Meter { Long lenderId; Boolean enabled; }
  static class Lender { Long id; }
  static final Integer DEFAULT_LEASE = 259200;

  boolean flag(Boolean enabled) { return enabled == Boolean.TRUE; }
  boolean off(Meter meter) { return Boolean.FALSE != meter.enabled; }
  boolean flags(Boolean a, Boolean b) { return a == b; }
  boolean ids(Meter meter, Lender lender) { return meter.lenderId == lender.id; }
  boolean lease(Integer lease) { return lease != DEFAULT_LEASE; }

  boolean small() {
    Integer first = 1;
    Integer second = Integer.valueOf(2);
    return first == second;
  }

  boolean moved(int extra) {
    Integer first = 1;
    first = first + extra;
    Integer second = 1;
    return first == second;
  }

  boolean large() {
    Integer first = 1000;
    Integer second = 1000;
    return first == second;
  }

  boolean literals() { return Stream.of(0, 1, 2).anyMatch(i -> i == Integer.valueOf(1)); }
  boolean indexes(List<Integer> found) { return Stream.of(0, 1, 2).anyMatch(i -> i == found.get(i)); }

  boolean fast(Long a, Long b) { return a == b || a.equals(b); }
  boolean ordered(Long a, Long b) { return a == b || (a != null && a.compareTo(b) == 0); }
  boolean other(Long a, Long b, Long c) { return a == b || a.equals(c); }

  boolean nulls(Long a, Long b) {
    if (a == null || b == null) {
      return a != b;
    }
    return a.equals(b);
  }

  boolean reloaded(Long a, Long b) {
    if (a == null || b == null) {
      a = fallback();
      return a != b;
    }
    return a.equals(b);
  }

  Long left;
  Long right;

  boolean fields() {
    if (left == null || right == null) {
      return left != right;
    }
    return left.equals(right);
  }

  Long fallback() { return 1000L; }

  @SuppressWarnings("removal")
  boolean created() { return new Boolean(true) == Boolean.TRUE; }

  Integer folded() { return Stream.of(0, 1, 2).reduce((first, second) -> first == second ? first : second).orElse(0); }

  boolean both(Long a, Long b) {
    if (a != null && b != null) {
      return a == b;
    }
    return false;
  }

  boolean present(Long a, Long b) {
    if (a != null || b != null) {
      return a == b;
    }
    return false;
  }

  boolean atMost(Integer a, Integer b) { return a.compareTo(b) < 0 || a == b; }
  boolean atMostStatic(Long a, Long b) { return Long.compare(a, b) < 0 || a == b; }
  boolean changed(Long a, Long b) { return a != b && !a.equals(b); }
  boolean sameOrdered(Long a, Long b) { return Long.compare(a, b) == 0 || a == b; }
  boolean joint(Long a, Long b) { return a == b && a.equals(b); }

  boolean parsed(String text) { return Boolean.valueOf(text) == Boolean.TRUE; }
  boolean stored(boolean on) {
    Boolean kept = on;
    return kept == Boolean.FALSE;
  }
  boolean deserialized(java.io.ObjectInputStream in) throws Exception {
    Boolean read = (Boolean) in.readObject();
    return read == Boolean.TRUE;
  }
  @SuppressWarnings("removal")
  boolean made(String text) {
    Boolean fresh = new Boolean(text);
    return fresh == Boolean.TRUE;
  }
  boolean lenient(Integer a, Integer b, boolean loose) { return a == b || (loose && a.equals(b)); }
  boolean tally(int n) {
    Integer seen = 0;
    Integer expected = 0;
    for (int i = 0; i < n; i++) {
      (seen)++;
      (expected)++;
    }
    return seen == expected;
  }
  boolean swapped(Integer other) {
    Integer x = 1;
    (x) = other;
    return x == Integer.valueOf(1);
  }
}
