package both;
import java.io.*;
class A {
  static void sb(int i) throws IOException {}
  static void sf(int i) throws FileNotFoundException, IOException {}
  void t1() {
    try { sb(1); } catch (IOException e) {}
    try { sb(100); } catch (IllegalStateException | IOException e) {} }
  void t2() {
    try { sb(1); } catch (IllegalStateException | IOException e) {}
    try { sb(100); } catch (IOException e) {} }
  void t3() {
    try { sb(1); } catch (IllegalStateException | IOException e) {}
    try { sb(100); } catch (IllegalStateException | IOException e) {} }
  void t4() { try { sb(1); } catch (IOException e) {} try { sb(100); } catch (IOException e) {} }
  void t5() { try { sb(1); } catch (IOException e) {} try { sb(100); } catch (IllegalStateException | IOException e) {} }
  void t6(Object a, Object b, Object c, Object d, Object g) { Runnable r = () -> { a.hashCode(); b.hashCode(); c.hashCode(); d.hashCode(); try { sb(1); } catch (IOException e) {} try { sb(100); } catch (IOException e) {} }; }
  void t7() { Runnable r = () -> { try { sb(1); } catch (IOException e) {} try { sb(100); } catch (IOException e) {} }; }
  static int x; static void v() {}
  void t8() { v(); try { sb(1); } catch (IOException e) {} v(); try { sb(100); } catch (IOException e) {} }
  void t9() { try { sb(1); } catch (IOException e) {} try { sb(100); } catch (IOException e) {} v(); }
}
