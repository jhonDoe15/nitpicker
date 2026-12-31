package handlers; import java.io.*; import java.util.*;
class Lo { int f; static int g; Object o; void w(int i) throws Exception { } int v() throws Exception { return 1; } static void t4(int i) throws Exception { }
  void a1() {
    while (g > 0) {
      try {
        w(1);
      } catch (Exception e) {
      }
    }
  }
  void a2() {
    while (g > 0) {
      try {
        w(1);
      } catch (Exception e) {
        // ignore
      }
    }
  }
  void a3() {
    for (int i = 0; i < 3; i++) {
      try {
        w(1);
      } catch (Exception e) {
      }
    }
  }
  void a4(List<String> l) {
    for (String s : l) {
      try {
        w(1);
      } catch (Exception e) {
      }
    }
  }
  void a5(String[] l) {
    for (String s : l) {
      try {
        w(1);
      } catch (Exception e) {
      }
    }
  }
  void a6(String[] l) {
    for (String s : l) {
      try {
        w(1);
      } catch (Exception e) { }
    }
  }
  void a7() {
    do {
      try {
        w(1);
      } catch (Exception e) {
      }
    } while (g > 0);
  }
  void a8() {
    while (true) {
      try {
        w(1);
      } catch (Exception e) {
      }
    }
  }
  void a9() {
    if (g > 0)
      try {
        w(1);
      } catch (Exception e) { }
  }
  void b1() {
    try {
      throw new Exception();
    } catch (Exception e) {
    }
  }
  void b2() {
    try {
      throw new Exception();
    } catch (Exception e) { }
  }
  void b3() {
    try {
      while (true) w(1);
    } catch (Exception e) { }
  }
  void b4() {
    try {
      while (true) w(1);
    } catch (Exception e) {
      // x
    }
  }
  void b5() {
    try {
      w(1);
    } catch (Exception e) {
      return;
    }
    f++;
  }
  void b6() {
    try {
      w(1);
    } catch (Exception e) {
      return;
    }
  }
  void b7() {
    for (;;) {
      try {
        w(1);
      } catch (Exception e) {
        continue;
      }
    }
  }
  void b8() {
    while (g > 0) {
      try {
        w(1);
      } catch (Exception e) {
        // ignored
        continue;
      }
    }
  }
  void c1() { try (InputStream i = new FileInputStream("a")) { w(1); } catch (Exception e) { } f++; }
  void c2() { try (InputStream i = new FileInputStream("a")) { w(1); w(2); } catch (Exception e) { } }
  void c3(InputStream q) { try (q) { w(1); w(2); } catch (Exception e) { } }
  void c4() { try { try { w(1); } finally { f++; } } catch (Exception e) { } }
  void c5() { try { try { w(1); } finally { f++; } } catch (Exception e) { } f++; }
  void c6() { try { try { w(1); } catch (Error e) { f++; } } catch (Exception e) { } f++; }
  void c7() { try { try { w(1); } catch (Error e) { throw e; } } catch (Exception e) { } f++; }
  void c8() { try { synchronized (o) { w(1); } } catch (Exception e) { } f++; }
  void c9() { try { synchronized (o) { w(1); } } catch (Exception e) { } }
  void d1() { try { if (g > 1) w(1); else w(2); } catch (Exception e) { } f++; }
  void d2() { try { switch (g) { case 1: w(1); break; default: w(2); } } catch (Exception e) { } f++; }
  void d3() { try { if (g > 1) return; w(1); } catch (Exception e) { } f++; }
  void d4() { try { if (g > 1) return; w(1); } catch (Exception e) { } }
  int d5() { try { if (g > 1) return 3; w(1); } catch (Exception e) { } return f; }
  int d6() { try { return v(); } catch (Exception e) { } return f; }
  void d7() { try { if (g > 1) throw new Exception(); } catch (Exception e) { } f++; }
  void d8() { try { if (g > 1) throw new Exception(); } catch (Exception e) { } }
  void d9() { try { if (g > 1) w(1); else throw new Exception(); } catch (Exception e) { } }
  void e1() { try { if (g > 1) w(1); else throw new Exception(); } catch (Exception e) { } f++; }
  void e2(boolean b) { try { if (b) { w(1); return; } } catch (Exception e) { } f++; }
  int e3(int q) { q = 1; try { w(1); } catch (Exception e) { } return q; }
  int e4(int a, int b, int c, int d, int q) { try { w(1); } catch (Exception e) { } return q; }
  Object e5(Object q) { try { w(1); } catch (Exception e) { } return (String) q; }
  int e6(int[] q) { try { w(1); } catch (Exception e) { } return q[0]; }
  boolean e7(boolean q) { try { w(1); } catch (Exception e) { } return !q; }
  int e8() { int r = 0; try { r = v(); } catch (Exception e) { } return r; }
  int e9() { int r; try { r = v(); return r; } catch (Exception e) { } return 0; }
  void h1() { try { Object x = null; } catch (Exception e) { } }
  void h2(long q) { try { o = null; } catch (Exception e) { } }
  void h3(long q) { try { o.hashCode(); } catch (Exception e) { } }
  void h4(Object q) { try { q.hashCode(); } catch (Exception e) { } }
  void h5(int a, int b, int c, int d, Object q) { try { q.hashCode(); } catch (Exception e) { } }
  void h6(int a, int b, int c, int d, Object q) { try { q.notify(); } catch (Exception e) { } }
  void h7(int a) { try { a = a / a; } catch (Exception e) { } }
  void h8(int[] a) { try { a[0] = 1; } catch (Exception e) { } }
  void h9() { try { new Lo(); } catch (Exception e) { } }
  void i1() { try { this.w(-1); } catch (Exception e) { } }
  void i2() { try { t4(6); } catch (Exception e) { } }
  void i3() { int x; try { x = v(); } catch (Exception e) { } }
  void i4() { try { g = 1; } catch (Exception e) { } }
  void i5() { try { ; } catch (Exception e) { } }
  void i6() { try { t4(1); return; } catch (Exception e) { } f++; }
  void i7() { try { w(1); } catch (Exception e) { } try { w(1); } catch (Exception e) { } }
  Runnable i8() { return () -> { try { w(1); } catch (Exception e) { } }; }
  int i9(int q) { for (int i = 0; i < 9; i++) { try { w(1); return 1; } catch (Exception e) { } } return 2; }
  int j1(int q) { for (int i = 0; i < 9; i++) { try { w(1); } catch (Exception e) { } } return 2; }
  int j2(int q) { while (true) { try { w(1); break; } catch (Exception e) { } } return 2; }
  int j3(int q) { while (true) { try { w(1); break; } catch (Exception e) { continue; } } return 2; }
  void j4(int q) { if (q > 1) { try { w(1); } catch (Exception e) { return; } } else f++; }
  void j5(int q) { if (q > 1) { try { w(1); } catch (Exception e) { return; } } }
  void j6() { try { w(1); } catch (Exception e) { } finally { } }
  void j7() { try { w(1); } catch (Exception e) { } synchronized (o) { } }
  void j8() { try { w(1); } catch (Exception e) { assert true; } }
  void j9() { try { w(1); } catch (Exception e) { class Q { } } }
  void k1() { try { w(1); } catch (Exception e) { Object x; } }
  Lo() { }
}
