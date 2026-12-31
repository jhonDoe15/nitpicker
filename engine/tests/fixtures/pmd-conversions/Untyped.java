import java.util.*;

class Untyped<T> {
  T t;
  Untyped<T> next;
  int n;

  Untyped<T> getNext() {
    return next;
  }

  class Inn<X> {
    Inn(X x) {}
  }

  static class Rec<R extends Rec<R>> {}

  static class RecI extends Rec<RecI> {}

  void a(List<Integer> li, List<Untyped<T>> l) {
    li.sort(Comparator.comparing(x -> x.intValue()));
    li.sort(Comparator.comparingInt(x -> x.intValue()));
    l.sort(Comparator.comparing(x -> x.getNext().getNext().n));
    l.sort(Comparator.comparingInt(x -> x.getNext().getNext().n));
    Map<String, String> m = new TreeMap<String, String>(Comparator.reverseOrder());
    Map<String, String> k = new TreeMap<String, String>(Collections.reverseOrder());
    Object o = new Inn("a");
    Rec<RecI> r = new Rec<RecI>();
    T own = (T) Untyped.this.t;
    T same = (T) this.t;
  }
}
