import java.util.*;
import java.util.function.*;

class Boxes<T, N extends Number> {
  int i;
  long l;
  Integer box;
  Long lbox;
  Character cbox;
  Object o;
  double d;
  byte by;
  Byte bybox;
  T t;
  N n;

  void take(int x) {}

  void take(long x) {}

  void obj(Object x) {}

  void one(Integer x) {}

  void lng(long x) {}

  void num(Number n) {}

  <X> X id(X x) {
    return x;
  }

  <X extends Comparable<X>> X cmp(X a, X b) {
    return a;
  }

  void many(Object... xs) {}

  void ints(Integer... xs) {}

  void il(List<Integer> l) {}

  int a() {
    return Integer.valueOf(i);
  }

  Integer a1() {
    return Integer.valueOf(i);
  }

  int a2() {
    return box.intValue();
  }

  long a3() {
    return box.intValue();
  }

  long a4() {
    return box.longValue();
  }

  Object a5() {
    return Integer.valueOf(i);
  }

  Object a6() {
    return box.intValue();
  }

  Number a7() {
    return Integer.valueOf(1);
  }

  long a8() {
    return box.byteValue();
  }

  int a9() {
    return lbox.intValue();
  }

  T a10() {
    return (T) Integer.valueOf(3);
  }

  void x() {
    i = Integer.valueOf(i);
    box = Integer.valueOf(box);
    box = new Integer(i);
    box = new Integer("2");
    box = new Integer(box);
    i = Integer.valueOf("2");
    box = Integer.valueOf("2");
    l = Integer.valueOf("2");
    l = Long.valueOf("2", 3);
    i = Integer.valueOf("2", 3);
    o = Integer.valueOf("2");
    boolean bo = Boolean.valueOf("true");
    boolean b1 = Boolean.valueOf(bo);
    char c = cbox.charValue();
    int c2 = cbox.charValue();
    char c3 = Character.valueOf('a');
    d = Double.valueOf("2");
    Integer.valueOf(i).toString();
    Integer.valueOf(2).equals(box);
    box.intValue();
    Integer.valueOf(i);
    String s = "" + Integer.valueOf(i);
    s = "" + box.intValue();
    s += box.intValue();
    take(box.intValue());
    take(Integer.valueOf(i));
    obj(Integer.valueOf(i));
    obj(box.intValue());
    one(Integer.valueOf(i));
    lng(box.intValue());
    lng(box.longValue());
    num(Integer.valueOf(i));
    id(Integer.valueOf(i));
    id(box.intValue());
    cmp(Integer.valueOf(i), box);
    many(Integer.valueOf(i), 2);
    many(Integer.valueOf(i));
    ints(Integer.valueOf(i));
    ints(1, Integer.valueOf(i));
    int q = box.intValue() + 1;
    long q2 = box.longValue() + 1;
    double q3 = box.doubleValue() * 2;
    double q4 = box.intValue() / 2.0;
    boolean q5 = box.intValue() == i;
    boolean q6 = box.intValue() == box.intValue();
    boolean q7 = box.intValue() < lbox.longValue();
    boolean q8 = Integer.valueOf(i) == box;
    boolean q9 = box.intValue() == lbox;
    boolean r0 = Boolean.valueOf(bo) && bo;
    boolean r1 = !Boolean.valueOf(bo).booleanValue();
    int r2 = -box.intValue();
    int r3 = ~box.intValue();
    int r4 = 1 << box.intValue();
    int r5 = box.intValue() << 2;
    int r6 = 1 << lbox.intValue();
    long r7 = lbox.longValue() >>> 1;
    int r8 = i & box.intValue();
    boolean r9 = bo | Boolean.valueOf(bo);
    int[] ar = {box.intValue(), 2};
    Integer[] ar2 = {Integer.valueOf(1), 2};
    long[] ar3 = {box.intValue()};
    ar[box.intValue()] = 2;
    ar[bybox.intValue()] = 1;
    int[] ne = new int[box.intValue()];
    int t1 = bo ? box.intValue() : 1;
    Integer t2 = bo ? Integer.valueOf(1) : null;
    Integer t3 = bo ? Integer.valueOf(1) : 2;
    Object t4 = bo ? Integer.valueOf(1) : "s";
    long t5 = bo ? box.intValue() : 2L;
    double t6 = bo ? box.doubleValue() : 2;
    one(bo ? Integer.valueOf(1) : null);
    if (Boolean.valueOf(bo)) {}
    while (Boolean.valueOf(bo).booleanValue()) {}
    assert Boolean.valueOf(bo) : Integer.valueOf(2);
    for (; Boolean.valueOf(bo); ) {}
    do {} while (Boolean.valueOf(bo));
    switch (box.intValue()) {
      case 1:
        break;
      default:
    }
    switch (cbox.charValue()) {
      case 'a':
        break;
      default:
    }
    int s1 =
        switch (i) {
          case 1 -> box.intValue();
          default -> {
            yield Integer.valueOf(3);
          }
        };
    long k1 = (long) box.intValue();
    long k2 = (long) Integer.valueOf(i);
    byte k3 = (byte) box.intValue();
    Object k4 = (Object) Integer.valueOf(i);
    int k5 = (int) lbox.longValue();
    Integer k6 = (Integer) box.intValue();
    int k7 = (int) box.intValue();
    double k8 = (double) box.longValue();
    Supplier<Integer> f1 = () -> Integer.valueOf(1);
    Supplier<Integer> f2 =
        () -> {
          return Integer.valueOf(i);
        };
    IntSupplier f3 = () -> box.intValue();
    IntSupplier f4 =
        () -> {
          return box.intValue();
        };
    Function<Integer, Integer> f5 = a -> a.intValue();
    Function<Integer, Integer> f6 = (Integer a) -> a.intValue();
    Function<Integer, Long> f7 = a -> a.longValue();
    ToIntFunction<Integer> f8 = a -> a.intValue();
    ToLongFunction<Integer> f9 = a -> a.longValue();
    ToLongFunction<Integer> g1 = (Integer a) -> a.longValue();
    IntFunction<Integer> g2 = a -> Integer.valueOf(a);
    Comparator<Integer> g3 = (a, b) -> a.intValue() - b.intValue();
    Predicate<Boolean> g4 = a -> a.booleanValue();
    List<Integer> li = new ArrayList<>();
    li.add(Integer.valueOf(3));
    li.remove(Integer.valueOf(3));
    li.remove(box.intValue());
    li.set(0, Integer.valueOf(i));
    Map<String, Long> m = new HashMap<>();
    m.put("a", Long.valueOf(1L));
    m.put("a", Long.valueOf(i));
    li.stream().mapToInt(a -> a.intValue()).sum();
    li.stream().map(a -> a.longValue()).count();
    li.get(0).intValue();
    int h = li.get(0).intValue();
    long h2 = m.get("a").intValue();
    Arrays.asList(Integer.valueOf(1), box);
    List.of(Integer.valueOf(1));
    int w = n.intValue();
    Optional<Integer> op = Optional.of(Integer.valueOf(2));
    var vv = Integer.valueOf(3);
    var v2 = box.intValue();
    for (int z : ar) {
      li.add(Integer.valueOf(z));
    }
    i += box.intValue();
    box += Integer.valueOf(1);
    synchronized (Integer.valueOf(1)) {
    }
    (Integer.valueOf(i)).hashCode();
    int aa = (box.intValue());
    float ff = Float.valueOf("2");
    short sh = Short.valueOf("2");
    byte bb = Byte.valueOf(by);
    Object lam = (IntSupplier) () -> box.intValue();
  }
}
