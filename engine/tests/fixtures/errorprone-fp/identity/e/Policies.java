package e;

import java.util.Date;
import java.util.List;

class Policies {
  static class Policy {
    String name;
    Policy stored;

    @Override public boolean equals(Object o) { return o instanceof Policy; }
    @Override public int hashCode() { return 1; }

    boolean duplicate(List<Policy> siblings) { return siblings.stream().anyMatch(p -> p != this && p.name.equals(name)); }
    boolean self() { return this == stored; }
    boolean names(Policy other) { return other.name == name; }
    boolean same(Policy other) { return stored == other; }
    int others(List<Policy> all) { int n = 0; for (Policy p : all) { if (p != this) n++; } return n; }
    boolean rebound(List<Policy> all) { for (Policy p : all) { p = p.stored; if (p == this) return true; } return false; }
    boolean first(List<Policy> all) { return all.get(0) == this; }
  }

  boolean dates(Date a, Date b) { return a == b || (a != null && b != null && a.compareTo(b) == 0); }
  boolean equal(Policy a, Policy b) { return a == b || a.equals(b); }
  boolean mixed(Policy a, Policy b, Policy c) { return a == b || a.equals(c); }

  boolean changed(Policy before, Policy after) {
    if (before == null || after == null) {
      return before != after;
    }
    return !before.equals(after);
  }

  boolean present(Policy before, Policy after) {
    if (before != null && after != null) {
      return before != after;
    }
    return false;
  }

  boolean either(Policy a, Policy b) { if (a != null || b != null) { return a == b; } return false; }
  boolean atMost(Date a, Date b) { return a.compareTo(b) < 0 || a == b; }
  boolean changed(Policy a, Policy b) { return a != b && !a.equals(b); }
}
