import java.io.*;
import java.util.*;
import java.util.function.*;

class Casts<T, N extends Number, S extends String> {
  int i;
  long l;
  short sh;
  byte by;
  char ch;
  float f;
  double d;
  Integer box;
  Object o;
  String s;
  T t;
  N n;
  List<String> ls;
  List raw;
  List<?> lq;
  List<? extends Number> le;
  T[] ta;
  S st;
  Object[] oa;
  int[] ia;

  void m(Object x) {}

  void m(String x) {}

  void k(long x) {}

  <X> X id(X x) {
    return x;
  }

  static <X> List<X> lst() {
    return null;
  }

  static <X> X[] arr(X... x) {
    return x;
  }

  Object a() {
    return (String) s;
  }

  Object b() {
    return (Object) s;
  }

  String c() {
    return (String) o;
  }

  String c2() {
    return (String) s;
  }

  long d1() {
    return (long) i;
  }

  int d2() {
    return (int) l;
  }

  double d3() {
    return (double) i / 2;
  }

  Integer d4() {
    return (Integer) i;
  }

  int d5() {
    return (int) box;
  }

  int d6() {
    return (Integer) box;
  }

  Object d7() {
    return (int) box;
  }

  Long d8() {
    return (long) i;
  }

  T e1() {
    return (T) o;
  }

  T e2() {
    return (T) t;
  }

  T[] e3() {
    return (T[]) new Object[2];
  }

  Object e4() {
    return (Object) t;
  }

  Number e5() {
    return (Number) n;
  }

  Number e6() {
    return (Number) o;
  }

  N e7() {
    return (N) (Number) n;
  }

  String e8() {
    return (String) st;
  }

  List<String> e9() {
    return (List<String>) raw;
  }

  List f0() {
    return (List) ls;
  }

  Collection<String> f1() {
    return (Collection<String>) ls;
  }

  List<?> f2() {
    return (List<?>) ls;
  }

  List<Object> f3() {
    return (List<Object>) (List) ls;
  }

  List<Number> f4() {
    return (List<Number>) le;
  }

  List<? extends Number> f5() {
    return (List<? extends Number>) le;
  }

  void x() {
    m((Object) s);
    m((String) s);
    m((Object) null);
    String nn = (String) null;
    k((long) i);
    k((int) i);
    ((Object) s).hashCode();
    ((String) o).length();
    ((String) s).length();
    ((List) ls).add(2);
    ((Collection<String>) ls).size();
    (((Object) t)).toString();
    ((Object) ta).toString();
    ((Object[]) ta)[0] = 1;
    ((Object) oa).hashCode();
    double z1 = (double) i / l;
    double z2 = (double) i * d;
    double z3 = i * (double) d;
    long z4 = (long) i * i;
    long z5 = (long) i * l;
    long z6 = (long) i << 2;
    int z7 = (int) by << 2;
    int z8 = 1 << (int) by;
    int z9 = 1 << (int) l;
    int y1 = (int) ch + 1;
    int y2 = (int) by + by;
    float y3 = (float) i / 2;
    float y4 = (float) i * f;
    boolean y5 = (long) i > l;
    boolean y6 = (double) i > l;
    boolean y7 = (long) i == l;
    boolean y8 = (int) ch == 'a';
    boolean y9 = (Object) s == o;
    boolean x1 = (Object) s == s;
    int x2 = -(int) by;
    int x3 = ~(int) by;
    long x4 = -(long) i;
    int x5 = (int) by & 3;
    int x6 = (int) by | (int) sh;
    long x7 = (long) i | 3;
    int x8 = ia[(int) by];
    int x9 = ia[(int) l];
    String w1 = "" + (int) ch;
    String w2 = "" + (Object) s;
    String w3 = "" + (String) s;
    String w4 = (Object) i + "";
    String w5 = (char) i + "";
    s += (int) ch;
    String w6 = (int) i + "a";
    String w7 = "a" + (long) i;
    String w8 = 1 + (String) o;
    String w9 = (String) o + 1;
    boolean bo = true;
    Object v1 = bo ? (Object) s : o;
    Object v2 = bo ? (String) s : null;
    Object v3 = (Object) (bo ? s : i);
    long v4 = bo ? (long) i : 2;
    Object v5 = (bo ? s : o) == null ? (Integer) i : s;
    int v6 = (int) (bo ? 1 : 2);
    boolean v7 = (boolean) bo ? true : false;
    Runnable r1 = (Runnable) () -> {};
    Object r2 = (Runnable) () -> {};
    Object r3 = (Runnable & Serializable) () -> {};
    id((Runnable) () -> {});
    Supplier<String> r4 = (Supplier<String>) s::trim;
    Supplier<Object> r5 = () -> (Object) s;
    Supplier<Object> r6 =
        () -> {
          return (Object) s;
        };
    Supplier<String> r7 = () -> (String) s;
    Function<String, Object> r8 = q -> (Object) q;
    Object r9 = (Supplier<Object>) () -> (Object) s;
    Optional.of(s).map(q -> (Object) q);
    Optional.of(s).map(q -> (String) q);
    Optional.of(s).ifPresent(q -> m((Object) q));
    Optional.of(s)
        .map(
            q -> {
              return (CharSequence) q;
            });
    Optional.of(1).filter(q -> (boolean) q.equals(2));
    Callable0 cl = () -> (Object) s;
    ToLongFunction<Integer> tl = q -> (long) q;
    ls.stream().mapToLong(q -> (long) q.length());
    ls.stream().<Object>map(q -> (Object) q);
    ls.forEach(
        q -> {
          long zz = (long) i;
        });
    List<String> u1 = (List<String>) new ArrayList<String>();
    List<String> u2 = (List<String>) Collections.<String>emptyList();
    List<Object> u3 = (List<Object>) Casts.<Object>lst();
    List<String> u4 = (List<String>) (List<?>) ls;
    List<Object> u5 = (List<Object>) (List<?>) ls;
    Class<String> u6 = (Class<String>) s.getClass();
    Class<T> u7 = (Class<T>) t.getClass();
    int[] u8 = (int[]) ia.clone();
    int[] u9 = (int[]) o;
    Object p1 = (Object) ia;
    Object p2 = (Serializable) ia;
    Object[] p3 = (Object[]) arr("a", "b");
    Object p4 = (Comparable<String>) s;
    Comparable<String> p5 = (Comparable<String>) s;
    Comparable p6 = (Comparable) s;
    Iterable<? extends Object> p7 = (Iterable<?>) ls;
    for (Object q : (List<String>) ls) {}
    for (Object q : (Iterable<String>) ls) {}
    switch ((int) ch) {
      case 1:
        break;
      default:
    }
    switch ((String) s) {
      case "a":
        break;
      default:
    }
    if ((boolean) bo) {}
    assert (Boolean) bo : (Object) s;
    synchronized ((Object) s) {
    }
    int[] g1 = {(int) by, (int) l};
    Object[] g2 = {(Object) s, (String) o};
    long[] g3 = new long[(int) by];
    i = (int) i;
    i += (int) d;
    l += (long) i;
    d = (float) d;
    byte g4 = (byte) 3;
    byte g5 = (byte) i;
    char g6 = (char) 65;
    float g7 = (float) 2.0;
    long g8 = (long) 3;
    final int g9 = (int) 'a';
    Object h1 = (Object) this;
    Object h2 = (Casts) this;
    Casts<T, N, S> h3 = (Casts<T, N, S>) this;
    Object h4 = (Object) super.toString();
    Object h5 = (long) i;
    Object h6 = (Object) i;
    double h7 = (int) d;
    double h8 = (float) i;
    Object h9 = ((int) i);
    Object j1 = (Missing) o;
    Missing j2 = null;
    throw (RuntimeException) new IllegalStateException();
  }

  interface Callable0 {
    Object call() throws Exception;
  }

  static class Missing {}
}
