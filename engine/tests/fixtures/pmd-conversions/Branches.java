import java.util.*;
import java.util.function.*;
import java.util.stream.*;

class Branches {
  static class Box<T> {
    T v;

    T get() {
      return v;
    }
  }

  <T extends List<String>> void a(T in) {
    new Box<T>() {
      boolean z() {
        return get().size() == 0;
      }

      boolean y() {
        return v.size() == 0;
      }
    };
  }

  void l(
      List<Integer> li,
      Optional<Integer> op,
      boolean z,
      Integer box,
      String s,
      Object o,
      List<Integer> u4) {
    li.stream()
        .map(
            x -> {
              return x.longValue();
            })
        .toList();
    op.map(
        x -> {
          return x.doubleValue();
        });
    li.stream()
        .map(
            x -> {
              return Long.valueOf(x);
            })
        .toList();
    li.stream()
        .map(
            x -> {
              return Integer.valueOf(x);
            })
        .toList();
    Supplier<Integer> s1 = () -> z ? box.intValue() : 1;
    Function<Integer, Long> f1 = x -> z ? x.longValue() : 0;
    Function<Integer, Integer> f2 =
        x -> {
          return z ? x.intValue() : 0;
        };
    li.stream().map(x -> z ? x.intValue() : 0).toList();
    li.stream()
        .map(
            x -> {
              return z ? x.intValue() : 0;
            })
        .toList();
    Supplier<Object> s2 = () -> z ? (Object) s : o;
    Supplier<Long> s3 = () -> z ? (long) box : 0L;
    Supplier<Object> s4 =
        () -> {
          return z ? (Object) s : o;
        };
    IntSupplier s5 = () -> z ? box.intValue() : 1;
    IntSupplier s6 = () -> z ? (z ? box.intValue() : 2) : 1;
    IntSupplier s7 =
        () ->
            switch (s) {
              case "a" -> z ? box.intValue() : 2;
              default -> {
                yield z ? box.intValue() : 3;
              }
            };
    o.equals(z ? box.longValue() : 0);
    u4.add(z ? Integer.valueOf(s) : 1);
    u4.add(z ? box.intValue() : 1);
    int q = z ? box.intValue() : 1;
    Object w = z ? (z ? box.intValue() : 1) : s;
    long r = z ? box.intValue() : 1L;
  }

  Integer c(boolean z) {
    return z ? Integer.valueOf("1") : 2;
  }

  Long d(String s) {
    return s == null ? 0L : Long.valueOf(s);
  }

  Double e(String s) {
    return s == null ? 0d : Double.valueOf(s);
  }

  Boolean e2(String s) {
    return s == null ? true : Boolean.valueOf(s);
  }

  Integer e3(String s, Integer i) {
    return s == null ? i : Integer.valueOf(s);
  }

  int e4(String s, Integer i) {
    return s == null ? i : Integer.valueOf(s);
  }

  static <A, B extends A> A up(B b) {
    return (A) b;
  }

  static class T1<T> {
    <U extends T> void m(U u) {
      T t = (T) u;
    }

    <U extends T, V extends U> T n(V u) {
      return (T) u;
    }
  }

  static Object sw(int k) {
    return (Object)
        switch (k) {
          case 1 -> "a";
          default -> "b";
        };
  }

  static int sw2(int k) {
    return (int)
        switch (k) {
          case 1 -> 1;
          default -> 2;
        };
  }

  static String sw3(int k) {
    return (String)
        switch (k) {
          case 1 -> "a";
          default -> "b";
        };
  }

  static void as(short z) {
    short y = (short) (z = 3);
  }

  static class Bx<T> {
    <Q> Bx(Q q, T t) {}
  }

  void g() {
    Bx<String> b = new <Long>Bx<String>(1L, "a");
    Bx<String> b2 = new Bx<String>(1L, "a");
  }
}

class Settled {
  boolean z;
  Integer box;
  int i;
  Long lo;
  List<Integer> li;
  String s;
  Object o;

  static Object take(Object p) {
    return p;
  }

  static <T> T id(T p) {
    return p;
  }

  static Object run(Supplier<?> p) {
    return p;
  }

  static <T> T get(Supplier<T> p) {
    return p.get();
  }

  Supplier<Object> m() {
    take(z ? (z ? (Object) s : o) : "a");
    take(z ? (Object) s : o);
    id(z ? (Object) s : o);
    take(z ? (z ? box.intValue() : 1) : 2);
    id(z ? box.intValue() : 1);
    li.stream().map(x -> z ? (z ? (Object) x : s) : o).toList();
    li.stream().map(x -> z ? (Object) x : s).toList();
    li.stream()
        .map(
            x -> {
              return z ? (Object) x : s;
            })
        .toList();
    li.stream().map(x -> x == null ? null : (Number) x).toList();
    run(() -> z ? (Object) s : o);
    get(() -> z ? (Object) s : o);
    run(() -> z ? box.intValue() : 1);
    get(() -> z ? box.intValue() : 1);
    Supplier<Supplier<Object>> ss = () -> () -> z ? (Object) s : o;
    Supplier<Supplier<Integer>> s2 = () -> () -> z ? box.intValue() : 1;
    Object c1 = (Supplier<Object>) () -> z ? (Object) s : o;
    Object c2 = (Supplier<Integer>) () -> z ? box.intValue() : 1;
    Long t7 = z ? Long.valueOf(s) : 1;
    Long t8 = z ? 1L : z ? Long.valueOf(s) : 2L;
    Number n1 = z ? i : lo;
    Number n2 = z ? box.intValue() : lo;
    Object b1 = z ? Boolean.valueOf(z) : box;
    Object n3 = z ? Integer.valueOf(i) : lo;
    double dd = z ? lo.doubleValue() : 1;
    var v = z ? (Object) s : o;
    var v2 = z ? box.intValue() : 1;
    Object[] arr = {z ? (Object) s : o, z ? box.intValue() : 1};
    String t = "" + (z ? (Object) s : o) + (z ? box.intValue() : 1);
    int ww = 1 + (z ? box.intValue() : 1);
    if (z ? Boolean.valueOf(z) : z) return () -> z ? (Object) s : o;
    return () -> z ? box.intValue() : 1;
  }
}
