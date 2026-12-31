package resources;
import java.io.*;
class A {
  static class Res { static Class<?> classForName(String n) throws ClassNotFoundException { return null; } }
  void io() throws IOException {}
  void w(AutoCloseable a0) { int v = 1; try (AutoCloseable a = a0) { } catch (Exception x) { } v = 2; }
  void w2(AutoCloseable a0) { try (AutoCloseable a = a0) { } catch (Exception x) { } }
  void w3() { try (StringReader a = new StringReader("")) { } catch (Exception x) { } }
  void w4() { try (FileReader a = new FileReader("")) { } catch (IOException x) { } }
  void w5(AutoCloseable a) { try (a) { } catch (Exception x) { } }
  void w6(AutoCloseable a, AutoCloseable b) { try (a; b) { } catch (Exception x) { } }
  void w7(AutoCloseable a) { try (a) { ; } catch (Exception x) { } }
  void w8(AutoCloseable a) { try (a) { io(); } catch (Exception x) { } }
  void w9(AutoCloseable a) { try { try (a) { } } catch (Exception x) { } }
  void w10(AutoCloseable a) { try { try (a) { } io(); } catch (Exception x) { } }
  void w11(AutoCloseable a) { try { io(); try (a) { } } catch (Exception x) { } }
  void w12() { try (StringReader a = new StringReader("")) { } catch (Exception x) { } finally { } }
  void w13() { try (StringReader a = new StringReader("")) { } catch (Exception x) { } finally { v(); } }
  void v() {}
  void w14(AutoCloseable a) { try (a) { } catch (IOException e) { } catch (Exception x) { } }
  void w15() { try (AutoCloseable a = null) { } catch (Exception x) { } }
  void w16(AutoCloseable a) { try (a) { int q; } catch (Exception x) { } }
  int w17(AutoCloseable a) { try (a) { } catch (Exception x) { } return 1; }
  int w18(AutoCloseable a) { try (a) { return 1; } catch (Exception x) { } return 1; }
  void f1() { try { try { io(); } finally { } } catch (Exception e) { } }
  void f2() { try { try { io(); } finally { v(); } } catch (Exception e) { } }
  void f3() { try { try { io(); } finally { } io(); } catch (Exception e) { } }
  void f4() { try { v(); try { io(); } finally { } } catch (Exception e) { } }
  void b1() { try { while (true) { io(); break; } } catch (Exception e) { } }
  void b2() { try { while (true) { io(); io(); break; } } catch (Exception e) { } }
  void b3() { try { for (;;) { io(); break; } } catch (Exception e) { } }
  void b4() { try { while (true) { io(); break; } io(); } catch (Exception e) { } }
  void b5() { try { do { io(); } while (false); } catch (Exception e) { } }
  void b6() { try { l: { io(); break l; } } catch (Exception e) { } }
  void b7() { try { do { io(); break; } while (true); } catch (Exception e) { } }
  void b8(Object o) { try { while (true) { io(); if (o == null) break; } } catch (Exception e) { } }
  static class Cond { }
  static class Cond3 implements java.util.concurrent.locks.Condition { public void await() {} public void awaitUninterruptibly(){} public long awaitNanos(long l){return 1;} public boolean await(long l, java.util.concurrent.TimeUnit t){return true;} public boolean awaitUntil(java.util.Date d){return true;} public void signal(){} public void signalAll(){} }
  void c1(Cond c) { Runnable r = () -> { try { c.wait(); } catch (Exception e) {} }; }
  void c2(Cond c) { try { c.wait(); } catch (Exception e) {} }
  void c3(Cond3 c) { Runnable r = () -> { try { c.wait(); } catch (Exception e) {} }; }
  void c4(Cond3 c) { try { c.wait(); } catch (Exception e) {} }
  void c5(Cond3 c) { try { c.signal(); } catch (Exception e) {} }
  void c6(Runnable c) { try { c.wait(); } catch (Exception e) {} }
  void c7(Runnable c) { try { c.run(); } catch (Exception e) {} }
  void c8(Runnable c) { try { c.toString(); } catch (Exception e) {} }
  record R1(int a) { R1 { try { new FileInputStream("x"); } catch (IOException e) { } } }
  record R2(int a) {
    R2 {
      try { new FileInputStream("x"); } catch (IOException e) { }
    }
  }
  record R3(int a) { R3 {
      try { new FileInputStream("x"); } catch (IOException e) { }



    }
  }
  record R4() {
    R4 {
      try { new FileInputStream("x"); } catch (IOException e) { }
    }
  }
}
