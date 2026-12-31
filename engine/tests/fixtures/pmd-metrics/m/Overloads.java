package m;

import java.util.Collection;
import java.util.List;

class Overloads {
  static <E> boolean generic(List<E> self, Collection<? extends E> all) {
    return generic(self, (List<? extends E>) all);
  }

  static <E> boolean generic(List<E> self, List<? extends E> all) {
    return all.isEmpty();
  }

  static <E> boolean single(Collection<? extends E> all) {
    return single((List<? extends E>) all);
  }

  static <E> boolean single(List<? extends E> all) {
    return all.isEmpty();
  }

  static boolean plain(List<String> self, Collection<String> all) {
    return plain(self, (List<String>) all);
  }

  static boolean plain(List<String> self, List<String> all) {
    return all.isEmpty();
  }

  static <E> boolean exact(List<E> self, Collection<E> all) {
    return exact(self, (List<E>) all);
  }

  static <E> boolean exact(List<E> self, List<E> all) {
    return all.isEmpty();
  }
}
