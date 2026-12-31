package builders;
import java.util.*;
import java.util.concurrent.atomic.*;
class A1 { public boolean equals(Object o) { return org.apache.commons.lang3.builder.EqualsBuilder.reflectionEquals(this, o, Collections.<String>emptyList()); } }
class A2 { public boolean equals(Object o) { return org.apache.commons.lang3.builder.EqualsBuilder.other(this, o, Collections.<String>emptyList()); } }
class A3 { public boolean equals(Object o) { return new org.apache.commons.lang3.builder.EqualsBuilder().append(this, o).isEquals(); } }
class A4 { public boolean equals(Object o) { return lib.EqualsBuilder.reflectionEquals(this, o, Collections.<String>emptyList()); } }
class A5 { public boolean equals(Object o) { return lib.EqualsBuilder.reflectionEquals(this, o, "a"); } }
class A6 { public boolean equals(Object o) { return new lib.EqualsBuilder().append(this, o).isEquals(); } }
class A7 { public boolean equals(Object o) { return lib.EqualsBuilder.reflectionEquals(this, o); } }
class H { static boolean same3(Object a, Object b, Object c) { return true; } static boolean equalsx(Object a, Object b, Object c, Object d) { return true; } static boolean xEQUALS(int a, Object d) { return true; } static boolean same2(H a, Object d) { return true; } static boolean equalsB(int a, int c, Object d) { return true; } boolean equals3i(Object a, Object b, Object c) { return true; } boolean equals2i(Object a, Object b) { return true; }}
class B1 { Object v; public boolean equals(Object o) { return v == null && H.same3(this, o, v); } }
class B2 { Object v; public boolean equals(Object o) { return v == null && H.equalsx(v, o, v, v); } }
class B3 { Object v; public boolean equals(Object o) { return v == null && H.equalsB(1, 2, o); } }
class B4 { H v; public boolean equals(Object o) { return v == null && v.equals3i(v, o, v); } }
class B5 { H v; public boolean equals(Object o) { return v == null && v.equals2i(this, o); } }
class C1 implements Comparator { public int compare(Object a, Object b) { return 1; } boolean x(C1 c, Object o) { return c.compare(o, o) == 1; } }
class C2 { int compare(Object a, Object b) { return 1; } int compareTo(Object a) { return 1; } static int compare(Object a, String b) { return 1; } int compareTo(Object a, Object b) { return 1; } int compare(Object a) { return 1; } long compareTo(C1 a) { return 1; }
  boolean a(C2 c, Object o) { return c.compare(o, o) == 1; }
  boolean b(C2 c, Object o) { return c.compareTo(o) == 1; }
  boolean c(C2 c, Object o) { return c.compare(o) == 1; }
  boolean d(C2 c, Object o) { return c.compareTo(o, o) == 1; }
  boolean e(C2 c, Object o) { return c.compareTo(o) != -1; }
  boolean f(C2 c, Object o) { return compareTo(o) == 1; }
  boolean g(Object o) { return C3.compare(o, o) == 1; }
  boolean h(Object o) { return C3.compareTo(o) == 1; }
  <T> boolean i(C4<T> c, T o) { return c.compareTo(o) == 1; }
  boolean j(C4<String> c, String o) { return c.compareTo(o) == 1; }
  boolean k(C5 c, Object o) { return c.compareTo(o) == 1; }
  boolean l(C5 c, Object o) { return c.compare(o, o) == 1; }
}
class C3 { static int compare(Object a, Object b) { return 1; } static int compareTo(Object a) { return 1; } }
class C4<T> { int compareTo(T t) { return 1; } }
interface C5 { int compareTo(Object t); int compare(Object a, Object b); }
class S {
  int a(int a, int x) { return a << 1 + (x & 7); }
  int b(int a, int x) { return a << 1 + x; }
  int c(int a, int x) { return a << 0 + (x & 7); }
  int d(int a, int x) { return a << 32 + (x & 7); }
  int e(int a, int x) { return a << 40 + (x & 7); }
  int f(int a, int x) { return a << -1 + (x & 7); }
  long g(long a, int x) { return a << 24 + (x & 7); }
  int h(int a, int x) { return a << (x & 7) + 24; }
  int i(int a, int x) { return a << 24 + x % 8; }
  int j(int x) { return 1 << 24 + (x & 7); }
  int k(int a, int x) { return a << 8 + (x & 7); }
  int l(int a, int x) { return a << 8 + x; }
  int m(int a, int x) { return a << 24 - (x & 7); }
  int n(int a, int x) { return a << 100000 + (x & 7); }
  int o(int a, int x) { return a << 24 + 0 * x; }
  int p(int a, int x) { return a >> 24 + (x & 7); }
  long q(long a, int x) { return a << 8 + (x & 7); }
  int r(int a, int x) { int y = x & 7; return a << 24 + y; }
}
class L { static Object kpg; static AtomicReference cpu; static Object cpu2; static java.util.logging.Logger log;
  static void a() {
    if (kpg == null || cpu != null) {
      return;
    }
    long s = System.nanoTime();
    for (int i = 0; i < 100; i++) {
      a();
    }
    cpu = new AtomicReference(s);
    log.info("" + cpu);
  }
  static void b() {
    if (cpu2 != null) {
      return;
    }
    long s = System.nanoTime();
    for (int i = 0; i < 100; i++) {
      a();
    }
    cpu2 = new Object();
    log.info("" + cpu2);
  }
  static void c() {
    if (cpu != null) {
      return;
    }
    long s = System.nanoTime();
    cpu = new AtomicReference(s);
    log.info("" + cpu);
  }
  static void d() {
    if (kpg == null || cpu2 != null) {
      return;
    }
    cpu2 = new Object();
    log.info("" + cpu2);
  }
}
