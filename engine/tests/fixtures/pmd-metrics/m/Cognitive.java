package m;

import java.util.List;
import java.util.function.Supplier;

class Cognitive {
  private int count;

  static {
    if (Integer.MAX_VALUE > 3) System.gc();
  }

  int recursive(int n) {
    return n <= 1 ? 1 : n * recursive(n - 1);
  }

  int recursive(String text) {
    return recursive(text.length());
  }

  int twice(int n) {
    return this.twice(n - 1) + new Cognitive().twice(n - 2);
  }

  <T extends Comparable<T>> int generic(List<? extends T> items, T first) {
    return generic(items, first) + this.<T>generic(items, null);
  }

  int unknown(Missing value) {
    return unknown(value) + unknown(value.other());
  }

  int variable(Object... all) {
    return variable(1, 2) + variable();
  }

  boolean operators(boolean a, boolean b, boolean c, boolean d) {
    boolean one = a && b && c;
    boolean two = a && b || c && d;
    boolean three = a && !(b && c) && d;
    if (a && b) {
      if (a && b) return c;
    }
    return a || b || c && d;
  }

  void elseIfs(int n) {
    if (n == 1) {
      count = 1;
    } else if (n == 2) {
      if (count > 1) count = 2;
    } else if (n == 3 || n == 4) {
      count = 4;
    } else {
      if (count > 2) {
        count++;
      } else count--;
    }
    if (n > 3) if (n > 4) count++; else count--;
  }

  void nesting(List<Integer> items) {
    for (int item : items) {
      for (int i = 0; i < item; i++) {
        while (count < 4) {
          do {
            try {
              switch (count) {
                case 1 -> count = item > 2 ? 3 : 4;
                default -> count++;
              }
            } catch (RuntimeException e) {
              if (e != null) continue;
            } finally {
              if (count > 1) break;
            }
          } while (count > 2);
        }
      }
    }
    Supplier<Integer> lazy = () -> {
      if (count > 1) return 1;
      return items.isEmpty() ? 2 : 3;
    };
    Object nested = new Object() {
      int nesting(List<Integer> own) {
        if (own.isEmpty()) Cognitive.this.nesting(own);
        return nesting(own);
      }
    };
  }

  int expression(int n) {
    return switch (n) {
      case 1 -> n > 2 ? 1 : 2;
      default -> {
        if (n > 1) yield 3;
        yield 4;
      }
    };
  }

  enum Kind {
    A {
      @Override int rank() { return count() > 1 ? 1 : 2; }
    },
    B;
    int rank() { if (count() > 2) return 3; return 4; }
    static int count() { return 1; }
  }

  record Pair(int left, int right) {
    Pair {
      if (left > right) throw new IllegalArgumentException();
    }

    Pair(int both) {
      this(both, both > 1 ? 1 : 2);
    }
  }
}
