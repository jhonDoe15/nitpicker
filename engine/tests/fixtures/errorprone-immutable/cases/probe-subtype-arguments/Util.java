import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

class Util {
  static <@ImmutableTypeParameter T> void list(List<T> l) {}

  static <@ImmutableTypeParameter T> void coll(Collection<? extends T> l) {}

  static <@ImmutableTypeParameter K, V> void map(Map<K, V> m) {}

  static <@ImmutableTypeParameter T> void iter(Iterable<T> i) {}

  static <@ImmutableTypeParameter T> T first(List<T> l) {
    return null;
  }

  static class Box<E> extends ArrayList<E> {}

  static class StrBox extends ArrayList<StringBuilder> {}

  static class Pair<A, B> extends HashMap<B, A> {}

  static class Raw extends ArrayList {}
}
