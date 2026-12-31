import java.util.*;
import java.util.function.*;

class Bounds<E> {
  static class Ord<T> implements Comparator<T> {
    public int compare(T a, T b) {
      return 0;
    }

    static <C extends Comparable> Ord<C> natural() {
      return null;
    }

    <S extends T> Ord<S> reverse() {
      return null;
    }
  }

  Comparator<? super E> a() {
    return (Comparator<? super E>) Ord.natural().reverse();
  }

  Comparator<? super E> b() {
    return (Comparator<? super E>) Ord.natural();
  }

  Comparator<? super E> c(Ord<Comparable> o) {
    return (Comparator<? super E>) o.reverse();
  }

  Comparator<? super E> d(Ord<Comparable> o) {
    return (Comparator<? super E>) o;
  }

  Comparator<? super String> d2(Ord<Comparable> o) {
    return (Comparator<? super String>) o;
  }

  Comparator<? super String> d3(Ord<Object> o) {
    return (Comparator<? super String>) o;
  }

  <X extends Enum> X e(Class<X> c) {
    return (X) Enum.valueOf(c, "a");
  }

  <X extends Enum<X>> X f(Class<X> c) {
    return (X) Enum.valueOf(c, "a");
  }

  <X> String g(X value) {
    return "";
  }

  abstract static class Col<A, R> {
    static <E extends Enum<E>> Col<E, Set<E>> make() {
      return null;
    }
  }

  static final Col<Enum<?>, Set<? extends Enum<?>>> COL = (Col) Col.make();

  void h(int i, boolean z) {
    g(Integer.valueOf(i));
    g(Boolean.valueOf(z));
    g(Long.valueOf(i));
    g((Object) "a");
  }

  abstract static class Set2<E> extends AbstractSet<E> {
    Set2(Set<E> s) {}

    protected Set<E> kept() {
      return null;
    }

    public int size() {
      return 0;
    }

    public Iterator<E> iterator() {
      return null;
    }
  }

  abstract static class Turn<F, T> implements Iterator<T> {
    Turn(Iterator<? extends F> f) {}

    public boolean hasNext() {
      return false;
    }

    public T next() {
      return null;
    }

    abstract T turn(F f);
  }

  Set<List<? extends E>> i() {
    return new Set2<List<? extends E>>(null) {
      void x() {
        Object a = (Set<List<? extends E>>) kept();
        Object b = (Set<List<E>>) (Object) kept();
        Object c = (Set) kept();
      }

      public Iterator<List<? extends E>> iterator() {
        return new Turn<List<? extends E>, List<? extends E>>(kept().iterator()) {
          List<? extends E> turn(List<? extends E> f) {
            return f;
          }
        };
      }
    };
  }

  abstract static class Lit<T> {}

  static void runs(Runnable r) {}

  void j() {
    runs(() -> new Lit() {});
    runs(() -> new Lit<String>() {});
    Lit<String> l = new Lit<String>() {};
    Lit m = new Lit() {};
    Object n = new Lit<String>() {};
    Object o = new Lit<Object>() {};
  }
}
