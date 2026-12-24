package corner;

import java.util.ArrayList;
import java.util.List;

public abstract class Base<T> implements AutoCloseable {
  protected int count;
  protected static int total;
  private final List<String> names = new ArrayList<>();
  private T held;

  protected Base(int count) {
    super();
    this.count = count;
  }

  protected Base(int count, int extra) {
    this(count + extra);
  }

  public List<String> names() {
    return names;
  }

  public int count() {
    return this.count;
  }

  public T held() {
    return held;
  }

  public abstract int measure(T given, int... sizes);

  public static int total() {
    return total;
  }

  public boolean equals(Object left, Object right) {
    return left == right;
  }

  public static boolean equals(String text) {
    return text.isEmpty();
  }

  @Override
  public void close() {
    count = 0;
  }
}
