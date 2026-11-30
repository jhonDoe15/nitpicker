package e;

import java.util.List;
import java.util.function.Consumer;
import java.util.function.Supplier;

class F29InferredTarget {
  interface Action<T, E extends Exception> {
    void accept(T t) throws E;
  }

  static class Listener<T> {}

  static class SubListener<T> extends Listener<T> {}

  static <T, L extends Listener<T>> void run(L listener, Action<L, ? extends Exception> action) {}

  <T> void narrower(Action<Listener<T>, ? extends Exception> fork) {
    run(new SubListener<T>(), fork::accept);
  }

  <T> void same(Action<Listener<T>, ? extends Exception> fork) {
    run(new Listener<T>(), fork::accept);
  }

  static <T> void each(List<T> items, Consumer<? super T> action) {}

  void wider(List<String> items, Consumer<Object> sink) {
    each(items, sink::accept);
  }

  static <T> void take(Supplier<? extends T> source, T sample) {}

  void narrowerSupplier(Supplier<String> source, CharSequence sample) {
    take(source::get, sample);
  }

  static <T> void exact(List<T> items, Consumer<T> action) {}

  void exactWider(List<String> items, Consumer<Object> sink) {
    exact(items, sink::accept);
  }
}
