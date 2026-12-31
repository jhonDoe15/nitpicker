import java.util.*;
import java.util.function.*;

class Fluent {
  abstract static class Check<S extends Check<S, A>, A> {
    void isNull() {}

    S isNotNull() {
      return null;
    }

    S isEqualTo(Object o) {
      return null;
    }

    S getSelf() {
      return null;
    }

    A getActual() {
      return null;
    }
  }

  abstract static class TextCheck<S extends TextCheck<S>> extends Check<S, String> {
    S isShort() {
      return null;
    }

    int getSize() {
      return 0;
    }

    List<S> getAll() {
      return null;
    }
  }

  abstract static class AnyCheck<S extends AnyCheck<S, A>, A> extends Check<S, A> {
    S isAny() {
      return null;
    }
  }

  static class ObjectCheck<T> extends AnyCheck<ObjectCheck<T>, T> {
    ObjectCheck<T> isFine() {
      return this;
    }
  }

  enum Color {
    RED
  }

  static TextCheck<?> check(String s) {
    return null;
  }

  static <T> ObjectCheck<T> check(T t) {
    return null;
  }

  static <T extends Comparable<? super T>> AnyCheck<?, T> check(T t) {
    return null;
  }

  static TextCheck<? extends TextCheck<?>> bounded() {
    return null;
  }

  void a(String s, Object o) {
    check(s).isNotNull().isEqualTo(s);
    check(s).isShort().isNotNull().isEqualTo(s);
    check(s).isNotNull();
    check(o).isNotNull().isEqualTo(o);
    check(o).isFine().isNotNull().isEqualTo(o);
    check(o).isNull();
    boolean z = check(s).isNotNull().getActual().isEmpty();
    int n = check(s).getSelf().getSize();
    Runnable r = () -> check(s).isNotNull();
    Runnable q = () -> check(s).isNull();
    Runnable p = () -> check(o).isNull();
    TextCheck<?> t = check(s);
    t.isNotNull().isShort();
    bounded().isNotNull().isShort();
    check(s).getAll().get(0).isShort().isShort();
  }

  void b(Color c) {
    check(c).isNotNull().isEqualTo(c);
  }

  record Holder(Runnable run) {
    @Override
    public boolean equals(Object o) {
      return this.run == ((Holder) o).run;
    }

    @Override
    public int hashCode() {
      return 1;
    }
  }

  static class Own {
    Own next;
    int[] all;

    boolean same(Object o) {
      return this.next.next == ((Own) o).next.next && ((Own) o).all.length > 1;
    }
  }

  static class Box<T extends Comparable<T>> {
    Box<T> next;

    Box<T> getNext() {
      return null;
    }

    T getValue() {
      return null;
    }

    Box<?> getAny() {
      return null;
    }
  }

  static Box<? extends Integer> box() {
    return null;
  }

  Box<? extends Integer> field;
  TextCheck<?> self;

  void c(Box<?> some, Box<? super Integer> lower, Box<Integer> exact, List<? extends TextCheck<?>> all) {
    box().getNext().getNext().getNext();
    box().getAny().getNext().getAny().getNext();
    field.getNext().getNext().getAny().getAny();
    this.field.getNext().getAny().getNext();
    some.getNext().getNext().getAny().getNext();
    lower.getNext().getNext().getAny().getNext();
    exact.getNext().getNext().getAny().getNext();
    self.isNotNull().isShort().isShort();
    this.self.isNotNull().isShort().isShort();
    all.get(0).isShort().isShort();
    box().next.next.getNext();
    some.next.next.getNext();
    for (TextCheck<?> each : all) {
      each.isNotNull().isShort();
    }
  }

  static class Context {
    Settings getSettings() {
      return null;
    }
  }

  static class Settings {
    Sources getSources() {
      return null;
    }
  }

  static class Sources {
    void addLast(String name) {}
  }

  interface Start<C extends Context> {
    void on(C context);
  }

  static void starts(Start<?>... all) {}

  static void start(Start<?> one) {}

  void d() {
    starts((context) -> context.getSettings().getSources().addLast("a"));
    start((context) -> context.getSettings().getSources().addLast("a"));
    start((Context context) -> context.getSettings().getSources().addLast("a"));
  }
}
