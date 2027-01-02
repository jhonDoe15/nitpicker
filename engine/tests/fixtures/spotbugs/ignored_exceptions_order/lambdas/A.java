package lambdas;
import java.io.*;
class A {
  int f; static int sf;
  void io() throws IOException {}
  static void sio(Object o) throws IOException {}
  static void sl(long o) throws IOException {}
  static void sll(long o, Object p) throws IOException {}
  void l1(Object a) { Runnable r = () -> { try { sio(a); } catch (IOException e) {} }; }
  void l2(Object a) { Runnable r = () -> { try { io(); } catch (IOException e) {} }; }
  void l3(Object a, Object b, Object c, Object d, Object g) { Runnable r = () -> { a.hashCode(); b.hashCode(); c.hashCode(); d.hashCode(); try { sio(d); } catch (IOException e) {} try { sio(g); } catch (IllegalStateException | IOException e) {} }; }
  void l4(Object a, Object b, Object c, Object d, Object g) { Runnable r = () -> { a.hashCode(); b.hashCode(); c.hashCode(); d.hashCode(); try { sio(g); } catch (IOException e) {} }; }
  void l5(Object a, Object b, Object c, Object d, Object g) { Runnable r = () -> { a.hashCode(); b.hashCode(); c.hashCode(); io2(); try { sio(d); } catch (IOException e) {} }; }
  void io2() {}
  void l6(long a, long b) { Runnable r = () -> { try { sl(b); } catch (IOException e) {} Long.valueOf(a); }; }
  void l7(long a, long b) { Runnable r = () -> { Long.valueOf(a); Long.valueOf(a); try { sl(b); } catch (IOException e) {} }; }
  void l8(long a, long b, Object o) { Runnable r = () -> { Long.valueOf(a); Long.valueOf(b); try { sio(o); } catch (IOException e) {} }; }
  void l9(Object a, Object b, Object c, Object d) { java.util.function.Consumer<Object> r = x -> { a.hashCode(); b.hashCode(); c.hashCode(); d.hashCode(); try { sio(x); } catch (IOException e) {} }; }
  void l10(Object a, Object b, Object c) { java.util.function.Consumer<Object> r = x -> { a.hashCode(); b.hashCode(); c.hashCode(); try { sio(x); } catch (IOException e) {} }; }
  void l11(Object a, Object b, Object c) { java.util.function.Consumer<Object> r = x -> { a.hashCode(); b.hashCode(); c.hashCode(); f = 1; try { sio(x); } catch (IOException e) {} }; }
  void l12(Object a, Object b) { Runnable r = () -> { Object p = a, q = b; Object z = null; try { sio(z); } catch (IOException e) {} }; }
  void l13(Object a, Object b) { Runnable r = () -> { Object p = a, q = b; Object y = null; Object z = null; try { sio(z); } catch (IOException e) {} }; }
  void l14(Object a, Object b, Object c, Object d, Object g) { Runnable r = () -> { Runnable s = () -> { a.hashCode(); b.hashCode(); c.hashCode(); d.hashCode(); }; try { sio(g); } catch (IOException e) {} s.run(); }; }
  void l15(Object a, Object b, Object c, Object d, Object g) { Runnable r = new Runnable() { public void run() { try { sio(g); } catch (IOException e) {} } }; }
}
