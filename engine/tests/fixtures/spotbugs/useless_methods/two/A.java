package two;
import java.util.*;
class A {
  void a1() { List<String> m = new LinkedList<>(); m.add("a"); }
  void a2() { List<String> m = new ArrayList<>(); m.add("a"); }
  void a3() { List<String> m = new LinkedList<>(); m.add("a"); m.add("b"); }
  void a4() { int[] m = new int[2]; m[0] = 1; }
  void a5() { int[] m = new int[2]; }
  void a6() { int[] m = new int[2]; m[0] = 1; m[1] = 1; }
  void a7() { int[] m = {1, 2}; }
  void a8() { int[] m = {1, 2}; m[0] = 1; }
  void a9() { Object m = new Object(); }
  void b1() { int m = 1; }
  void b2() { int m = 1; m = 2; int k = m + 1; k++; }
  void b3() { }
  void b4() { return; }
  void b5() { int[] m = new int[2]; for (int i = 0; i < 2; i++) m[i] = i; }
  void b6() { int s = 0; for (int i = 0; i < 2; i++) s += i; }
  void b7(int k) { if (k > 0) { k++; } }
  void b8() { new ArrayList<String>().add("a"); }
  void b9() { new Object(); }
  void c1() { while (true) { } }
  void c2() { try { } catch (RuntimeException e) { } }
  void c3() { try { int i = 0; } catch (RuntimeException e) { } }
  void c4() { try { List<String> m = new ArrayList<>(); m.add("a"); } catch (RuntimeException e) { } }
  void c5() { try { List<String> m = new ArrayList<>(); m.add("a"); } finally { } }
  void c6() { List<Object> m = new ArrayList<>(); m.add(new Object()); }
  void c7() { List<Object> m = new ArrayList<>(); m.add(new StringBuilder()); }
  void c8() { List<Object> m = new ArrayList<>(); m.add(new ArrayList<Object>()); }
  void c9() { List<Object> m = new ArrayList<>(); m.add(new Date()); }
  void d1() { List<Object> m = new ArrayList<>(); m.add(new Foo()); }
  void d2() { List<Object> m = new ArrayList<>(); m.add(new Thread()); }
  void d3() { List<Object> m = new ArrayList<>(); m.add(new A()); }
  void d4() { List<Object> m = new ArrayList<>(); m.add(1); }
  void d5(List<Object> k) { List<Object> m = new ArrayList<>(); m.addAll(k); }
  void d6(List<Object> k) { List<Object> m = new LinkedList<>(); m.addAll(k); }
  void d7(int k) { List<Object> m = new LinkedList<>(); while (k > 0) { m.add("a"); k--; } }
  void d8(int k) { List<Object> m = new ArrayList<>(); while (k > 0) { m.add("a"); k--; } }
  void d9(int k) { List<Object> m = new ArrayList<>(); while (k > 0) { m.add("a"); } }
  void e1(int k) { List<Object> m = new ArrayList<>(); do { m.add("a"); } while (k > 0); }
  void e2(Object k) { List<Object> m = new ArrayList<>(); if (k == null) throw new RuntimeException(); m.add("a"); }
  void e3(Object k) { List<Object> m = new ArrayList<>(); m.add("a"); synchronized (this) { } }
  void e4() { List<Object> m = new ArrayList<>(); m.add("a"); try { m.add("b"); } catch (RuntimeException e) { m.add("c"); } }
  void e5() { List<Object> m = new ArrayList<>(); try { m.add("b"); } catch (RuntimeException e) { return; } m.add("d"); }
  static void e6() { long[][] m = new long[3][]; m[0] = new long[2]; m[1] = new long[9]; }
  static void e7(String[] a) { String[] m = new String[3]; m[0] = "a"; m[1] = a[0]; }
  static void e8(String[] a) { String[] m = new String[3]; m[0] = "a"; }
  static void e9() { Object[] m = new Object[3]; m[0] = "a"; m[1] = "b"; }
  class In { }
  void f1() { List<Object> m = new ArrayList<>(); m.add(new In()); }
  void f2() { List<Object> m = new LinkedList<>(); m.add(new byte[]{1, 2, 3}); }
  void f3() { List<Object> m = new LinkedList<>(); m.add(null); }
  void f4() { List<Object> m = new LinkedList<>(); m.clear(); }
  void f5() { List<Object> m = new LinkedList<>(); m.size(); m.add("a"); }
  private void f6() { try { List<Object> m = new LinkedList<>(); while (true) m.add("a"); } catch (RuntimeException e) { } }
  void g() { f6(); }
}
class Foo { int a = 1; }
