package m;

import java.util.List;
import java.util.Map;
import java.util.Set;
import static java.util.Map.entry;

public class Counts {
  public static final int LIMIT = 1;
  public static int open;
  public final int fixed = 1, second = 2;
  protected int hidden;
  public int[] many;

  public Counts() {}

  private Counts(int a, int b, int c) {}

  Counts(int a, int b, int c, int d) {}

  public static class Nested { public int value; }

  public interface Shown { int SIZE = 1; int size(); private int own() { return 1; } static void go() {} }

  public @interface Marked { int value() default 1; String[] names() default {}; }

  public enum Level { LOW, HIGH; public int rank; public static int all() { return 2; } }

  public record Point(int x, int y) { public Point { } public int sum() { return x + y; } public static int zero; }

  void receiver(Counts this, int a, int b) {}

  void arrays(final int[] a, List<? super Map<String, Set<int[]>>> b[], java.util.Map.Entry<String, ?> c, int... d) {}

  void nested(int n) {
    if (n > 1) {
      if (n > 2) {
        if (n > 3) {
          if (n > 4) open++;
        } else if (n > 5) {
          open--;
        }
        if (n > 6) open = 3;
      }
    } else {
      if (n > 7) open = 7;
    }
    if (n > 8) if (n > 9) new Object() { void run() { if (n > 10) open = 4; } };
  }

  void after(int n) {
    if (n > 1) { if (n > 2) open++; }
  }

  int density(int n, Object o) {
    switch (n) {
      case 1: { open++; open--; { open = 1; } }
      case 2, 3: if (n > 1) open++; break;
    }
    switch (n) {
    }
    switch (n) {
      default: Runnable r = () -> { open++; open--; open = 5; }; int k = 3;
        class Local { void go() { open++; open--; } }
        label: for (int i = 0; i < 3; i++, open++) { ; }
    }
    switch (o) {
      case String s -> { open++; open--; }
      case Integer i when i > 3 -> open++;
      default -> { }
    }
    return switch (n) {
      case 1 -> { open++; open--; open = 2; yield 3; }
      case 2 -> 4;
      default -> throw new IllegalStateException();
    };
  }

  { open = 3; }

  static { open = 4; int a = 1; }

  Runnable anonymous = new Runnable() {
    public int visible;
    @Override public void run() { open = 1; }
  };
}

interface Plain { int A = 1; void a(); default void b() { return; } }

class Empty {}
