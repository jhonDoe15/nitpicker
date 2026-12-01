package demo;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.function.Supplier;

public class Shapes<T extends Comparable<T>> extends ArrayList<Map<String, T>> {
  @Target(ElementType.TYPE_USE)
  @interface Tag {
    String value() default "";
  }

  static final Supplier<Integer> SUPPLIER = () -> {
    int total = 0;
    for (int i = 0; i < 3; i++) {
      total += i;
    }
    return total;
  };
  static final Function<String, Integer> LENGTH = text -> text.length();
  static final int PICK = Math.random() > 0.5 ? 1 : 2;
  static final int PLAIN = 4;
  private int count = 1;

  static {
    if (PLAIN > 1) {
      System.out.println("static");
    }
  }

  {
    count++;
  }

  {
  }

  private Shapes() {
    super();
  }

  Shapes(int count) {
    this.count = count;
  }

  <U extends Number & Comparable<U>> U largest(List<? extends U> values, U[] more, int[][] grid, T item) {
    Comparator<U> order = (left, right) -> left.compareTo(right);
    Runnable task = () -> {
      Runnable inner = () -> count++;
      inner.run();
    };
    Object anonymous = new Object() {
      @Override
      public String toString() {
        return count > 1 ? "many" : "few";
      }
    };
    class Local {
      void run() {
        if (count > 0) {
          count--;
        }
      }
    }
    return values.isEmpty() ? null : values.get(0);
  }

  static void generic(Map<String, List<Integer>> map, Map.Entry<String, Integer> entry, java.util.List<String> names, String... rest) {
  }

  static void annotated(List<@Tag String> items, @Deprecated int old, int array[]) {
  }

  static <E> void erase(E item, List<E> items, E[] array) {
  }

  abstract static class Base<A> {
    abstract A make();
  }

  static class Derived extends Base<String> {
    String value = "x";
    static int shared;

    @Override
    String make() {
      return value;
    }
  }

  interface Limits {
    int MAX = 10;

    default int twice(int n) {
      return n > MAX ? MAX : n * 2;
    }

    int cap();
  }

  enum Level {
    LOW(1),
    HIGH(2) {
      @Override
      int weight() {
        return base > 1 ? 10 : 20;
      }
    };

    final int base;

    Level(int base) {
      this.base = base;
    }

    int weight() {
      return base;
    }
  }

  record Pair(String left, int right) {
    Pair {
      if (right < 0) {
        throw new IllegalArgumentException();
      }
    }

    static int answer = 42;
  }
}
