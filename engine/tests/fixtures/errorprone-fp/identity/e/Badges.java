package e;

import java.util.Date;
import java.util.List;

class Badges {
  static class Badge {
    String name;
    Badge stored;

    @Override public boolean equals(Object o) { return o instanceof Badge; }
    @Override public int hashCode() { return 1; }

    boolean duplicate(List<Badge> siblings) { return siblings.stream().anyMatch(p -> p != this && p.name.equals(name)); }
    boolean self() { return this == stored; }
    boolean names(Badge other) { return other.name == name; }
    boolean same(Badge other) { return stored == other; }
    int others(List<Badge> all) { int n = 0; for (Badge p : all) { if (p != this) n++; } return n; }
    boolean rebound(List<Badge> all) { for (Badge p : all) { p = p.stored; if (p == this) return true; } return false; }
    boolean first(List<Badge> all) { return all.get(0) == this; }
  }

  boolean dates(Date a, Date b) { return a == b || (a != null && b != null && a.compareTo(b) == 0); }
  boolean equal(Badge a, Badge b) { return a == b || a.equals(b); }
  boolean mixed(Badge a, Badge b, Badge c) { return a == b || a.equals(c); }

  boolean changed(Badge before, Badge after) {
    if (before == null || after == null) {
      return before != after;
    }
    return !before.equals(after);
  }

  boolean present(Badge before, Badge after) {
    if (before != null && after != null) {
      return before != after;
    }
    return false;
  }

  boolean either(Badge a, Badge b) { if (a != null || b != null) { return a == b; } return false; }
  boolean atMost(Date a, Date b) { return a.compareTo(b) < 0 || a == b; }
  boolean differs(Badge a, Badge b) { return a != b && !a.equals(b); }
}
