package m;

import java.io.Closeable;
import java.io.IOException;
import java.util.List;
import java.util.function.IntPredicate;

abstract class Paths {
  enum Size { SMALL, MEDIUM, LARGE }

  sealed interface Shape permits Circle, Square {}

  record Circle(int radius) implements Shape {}

  record Square(int side) implements Shape {}

  private int seen;

  abstract int none(int a, String... rest);

  Paths() {
    this(1);
    seen = 2;
  }

  private Paths(int a) {
    super();
    if (a > 1 && a < 4 || a == 9) {
      seen = a;
    }
  }

  int ternaries(boolean a, boolean b, int c) {
    int first = a && b ? 1 : 2;
    int second = a ? b ? 3 : 4 : !b || a ? 5 : 6;
    boolean third = !(a && (b || c > 2)) || !b && (a ? b : c > 3);
    return a || b ? first : second + (third ? 1 : 0);
  }

  int whileLoops(int n) {
    while (n > 0) {
      n--;
      if (n == 5) {
        break;
      } else if (n == 7) {
        continue;
      }
      if (n == 9) return n;
    }
    while (true) {
      if (n++ > 3) break;
    }
    do {
      n += 2;
      if (n == 11) continue;
      if (n == 12) break;
    } while (n < 20 && n != 17);
    do n++; while (true && n < 100 || n > 1000);
    return n;
  }

  void labels(int[][] grid) {
    outer:
    inner:
    for (int[] row : grid) {
      for (int i = 0, j = 1; i < row.length && j > 0; i++, j += 2) {
        if (row[i] == 1) continue outer;
        if (row[i] == 2) break inner;
        if (row[i] == 3) break;
      }
    }
    done:
    {
      if (grid.length > 2) break done;
      seen++;
    }
    choice:
    if (grid.length > 3) {
      if (seen > 2) break choice;
      seen--;
    } else seen = 4;
    for (;;) {
      if (seen++ > 8) return;
    }
  }

  void forParts() {
    int i;
    for (i = 0, seen = 1; ; i++) {
      if (i > 3) break;
    }
    for (int k = seen > 1 ? 1 : 2; k < 3; k = k > 1 || seen > 1 ? 4 : 5) {
      seen++;
    }
    for (Object o : seen > 3 ? List.of(1) : List.of(2)) seen++;
  }

  int oldSwitch(int n, Size size) {
    switch (n) {
      case 1:
      case 2, 3:
        n++;
      case 4:
        n--;
        break;
      default:
        n = 9;
    }
    switch (n > 3 && seen > 2 ? 1 : 2) {
      case 1:
        return 4;
      case 5:
    }
    switch (size) {
      case SMALL:
        n++;
        break;
      case MEDIUM:
      case LARGE:
        n--;
    }
    switch (size) {
      case SMALL:
        n++;
    }
    switch (n) {
    }
    return n;
  }

  int arrows(Object o, Size size, Shape shape) {
    int a = switch (size) {
      case SMALL -> 1;
      case MEDIUM, LARGE -> {
        if (seen > 2) {
          yield 3;
        }
        yield seen > 4 ? 5 : 6;
      }
    };
    switch (shape) {
      case Circle c -> a++;
      case Square s -> a--;
    }
    switch (o) {
      case null -> a = 1;
      case String s when s.length() > 3 && s.isEmpty() -> a = 2;
      case Circle(int r) -> throw new IllegalStateException();
      case Integer i -> {
        if (i > 2) break;
        a++;
      }
      case null, default -> a = 4;
    }
    seen = switch (a) {
      case 1, 2:
        yield 4;
      case 3:
        seen++;
      default:
        yield 5;
    };
    call(switch (a) { case 1 -> a > 2 && seen > 1; default -> false; });
    return switch (o) {
      case Integer i when i > 3 -> i;
      case Integer i -> 4;
      default -> throw new IllegalArgumentException(a > 3 ? "x" : "y");
    };
  }

  void call(boolean flag) {
    assert flag : "never";
    assert flag && seen > 2;
    assert flag ? seen > 1 : seen > 2;
  }

  void tries(Closeable one) throws IOException {
    try (Closeable two = one; one) {
      seen++;
    } catch (IllegalStateException | IllegalArgumentException e) {
      if (seen > 1) throw e;
    } catch (RuntimeException e) {
      throw new IOException(e);
    } finally {
      seen = seen > 2 ? 1 : 0;
    }
    synchronized (this) {
      seen++;
    }
    ;
  }

  void inner(int n) {
    class Local {
      int deep(int k) {
        if (k > 1) return 1;
        return k > 0 && n > 0 ? 2 : 3;
      }
    }
    IntPredicate even = k -> k % 2 == 0 && k > 4;
    IntPredicate block = k -> {
      if (k > 2) {
        return true;
      }
      return k > 0 || n > 1;
    };
    Runnable run = new Runnable() {
      @Override
      public void run() {
        if (seen > 1) {
          while (seen < 3) seen++;
        }
        inner(3);
      }
    };
    interface Marker { int size(); }
    if (even.test(n) && block.test(n) == (new Object() { boolean yes() { return n > 1 && n < 3; } }).yes()) run.run();
  }
}
