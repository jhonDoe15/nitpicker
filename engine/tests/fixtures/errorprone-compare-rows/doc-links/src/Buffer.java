package p;

abstract class Buffer<K extends Comparable<K>, V> {
  /** As {@link #range(Object, Object, boolean)}; {@link #range(Comparable, Comparable, boolean)}; {@link #put(Object)}. */
  abstract void range(K from, K to, boolean forward);

  /** {@link #pick(Number)}, {@link #pick(Object)}, {@link #put(Comparable)}. */
  abstract <N extends Number> void pick(N value);

  abstract void put(V value);
}
