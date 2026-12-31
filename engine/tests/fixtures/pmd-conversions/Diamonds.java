import java.util.*;
import java.util.function.*;

class Diamonds<K, V> {
  interface Ent<A, B, E extends Ent<A, B, E>> {
    E next();
  }

  interface Ref<A, B, E extends Ent<A, B, E>> {
    E get();
  }

  static class Dummy implements Ent<Object, Object, Dummy> {
    public Dummy next() {
      return null;
    }
  }

  static final Ref<Object, Object, Dummy> A =
      new Ref<Object, Object, Dummy>() {
        public Dummy get() {
          return null;
        }
      };

  static class Box<T> {
    Box() {}

    Box(Diamonds<T, T> m) {}

    Box(List<T> l) {}

    Box(T one, int i) {}

    T get() {
      return null;
    }
  }

  static class Pair<A, B> {
    Pair(Diamonds<A, B> m) {}
  }

  abstract static class It<F, T> implements Iterator<T> {
    It(Iterator<? extends F> f) {}

    public boolean hasNext() {
      return false;
    }

    public T next() {
      return null;
    }

    abstract T turn(F f);
  }

  Pair<K, V> a() {
    return new Pair<K, V>(Diamonds.this);
  }

  Pair<K, V> b() {
    return new Pair<K, V>(this);
  }

  Pair<K, V> c(Diamonds raw) {
    return new Pair<K, V>(raw);
  }

  Object d(Diamonds raw) {
    return new Pair<K, V>(raw);
  }

  Set<Map.Entry<Class<? extends V>, V>> set() {
    return null;
  }

  Iterator<Map.Entry<Class<? extends V>, V>> e() {
    return new It<Map.Entry<Class<? extends V>, V>, Map.Entry<Class<? extends V>, V>>(
        set().iterator()) {
      Map.Entry<Class<? extends V>, V> turn(Map.Entry<Class<? extends V>, V> f) {
        return f;
      }
    };
  }

  void f() {
    new ArrayList<String>();
    new ArrayList<String>().size();
    var x = new ArrayList<String>();
    Object o = new ArrayList<String>();
    Object p = (List<String>) new ArrayList<String>();
    Object q = (Object) new ArrayList<String>();
    Object r = (List<String>) new ArrayList<String>(new ArrayList<String>());
    String s = "" + new ArrayList<String>();
    List<?> t = new ArrayList<String>();
    List<? super String> u = new ArrayList<Object>();
    Box<Object> v = new Box<Object>("a", 1);
    Object w = new Box<Object>("a", 1);
    take(new ArrayList<String>());
    Optional.of(new ArrayList<String>());
    Optional.of(new ArrayList<String>()).get().add("a");
    String y = Optional.of(new Box<String>()).get().get();
    Supplier<List<String>> z = () -> new ArrayList<String>();
    Supplier<Object> z2 =
        () ->
            new Comparator<String>() {
              public int compare(String a, String b) {
                return 0;
              }
            };
    Runnable run = () -> new ArrayList<String>();
    run(() -> new ArrayList<String>());
    same(() -> new ArrayList<String>());
    same(
        () -> {
          return new ArrayList<String>();
        });
    Comparator<?> c1 =
        new Comparator<String>() {
          public int compare(String a, String b) {
            return 0;
          }
        };
    Object c2 =
        new Comparator<Object>() {
          public int compare(Object a, Object b) {
            return 0;
          }
        };
    boolean b = o == new ArrayList<String>();
    Object t1 = b ? new ArrayList<String>() : null;
    (b ? new ArrayList<String>() : null).size();
    (b ? new ArrayList<Object>() : null).size();
    List<String>[] arr = new List[] {new ArrayList<String>()};
    throw new IllegalStateException(new ArrayList<String>().toString());
  }

  void over(List<String> l) {}

  void over(Collection<Integer> l) {}

  void g() {
    over(new ArrayList<String>());
    over(new HashSet<Integer>());
    take(new java.util.ArrayList<String>());
    take2(new Box<String>("some quite long text here", 1));
    take2(new Box<String>("a", 1));
    take2(new Box<String>("a", /* c */ 1));
  }

  void take(List<String> l) {}

  void take2(Box<String> l) {}

  void run(Runnable r) {}

  <T> T same(Supplier<T> s) {
    return s.get();
  }

  Diamonds() {
    this(new ArrayList<String>());
  }

  Diamonds(List<String> l) {}

  class In<Q> {}

  void h(Diamonds<String, String> m) {
    Diamonds<String, String>.In<String> i = m.new In<String>();
    In<String> j = this.new In<String>();
  }

  enum En {
    A(new ArrayList<String>());

    En(List<String> l) {}
  }

  abstract static class Token<T> {}

  static void takes(java.util.function.Supplier<?> made) {}

  void lambdas() {
    takes(() -> new Token() {});
    takes(() -> new Token<String>() {});
  }
}
