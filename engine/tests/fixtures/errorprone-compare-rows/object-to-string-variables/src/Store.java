package p;

class Store<K, V> {
  static final class Serdes<A, B> {}

  Serdes<K, V> serdes;

  <R> String query(R value) {
    return "with " + serdes;
  }

  String plain() {
    return "with " + serdes;
  }
}
class Engine {
  static final class Context<F> {}

  <F> F compile(Context<F> context) {
    throw new IllegalStateException("unsupported type " + context);
  }
}
