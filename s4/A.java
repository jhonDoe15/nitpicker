import java.util.*; import java.util.function.*; import java.util.stream.*;
class A {
  interface I { default void i(){} } interface J {}
  static class B {} static class C extends B implements I, J {} static class D extends B implements I, J {}
  static <T> T two(T a, T b){return a;}
  static <T extends B & I> T both(){return null;}
  static <T> void c(T a, T b, Consumer<T> f){}
  static <T extends Enum<T>> void en(Class<T> k, Consumer<T> f){}
  static <T extends Comparable<? super T>> void co(List<T> l, Consumer<T> f){}
  enum E { X }
  void m(List<Integer> li) {
    c(new C(), new D(), x -> { Object y = (B) x; });
    c(new C(), new D(), x -> { Object y = (I) x; });
    Object o = Stream.of(new C(), new D()).map(x -> (B) x).count();
    en(E.class, x -> { Object y = (E) x; });
    en(E.class, x -> { Object y = (Enum<E>) x; });
    co(li, x -> { Object y = (Integer) x; });
    Object p = Stream.of(1, "a").map(x -> (java.io.Serializable) x).count();
    Object q = Stream.of(List.of(1), Set.of(1)).map(x -> (Collection<Integer>) x).count();
    Object r = Stream.of(int.class, String.class).map(x -> (Class<?>) x).count();
  }
}
