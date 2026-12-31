package three;
import java.util.*;
class A {
  static int sf; int f; static final int K = 7;
  void t16() { int[] m = {1, 2}; m[0] = 1; }
  void t16b() { int[] m = {1, 2}; m[0]++; }
  static void s15() { short[] m = {1, 2}; }
  static void s16() { int[] m = new int[300]; m[0] = 1; m[1] = 1; }
  static void s17() { int[] m = new int[300]; m[0] = 1; m[1] = 20; }
  static void s16c() { int[] m = new int[3]; m[0] = 1; m[1] = 2000; }
  static void s15c() { int[] m = new int[3]; m[0] = 1; m[1] = 20; m[1] = 2;}
  static void s14() { int[] m = new int[20]; m[0] = 1; m[1] = 1; }
  void n1() { int n = 3; List<Object> m = new ArrayList<>(); for (int i = 0; i < n; i++) m.add("a"); }
  void n2() { int n = f; List<Object> m = new ArrayList<>(); for (int i = 0; i < n; i++) m.add("a"); }
  void n3() { int n = sf; List<Object> m = new ArrayList<>(); for (int i = 0; i < n; i++) m.add("a"); }
  void n4(String[] a) { List<Object> m = new ArrayList<>(); for (int i = 0; i < a.length; i++) m.add(a[i]); }
  void n5(String[] a) { List<Object> m = new ArrayList<>(); for (String s : a) m.add(s); }
  void n6(List<String> a) { List<Object> m = new ArrayList<>(); for (String s : a) m.add(s); }
  void n7(int k) { List<Object> m = new ArrayList<>(); m.add("a"); int z = 5 / k; }
  void n8(Object k) { List<Object> m = new ArrayList<>(); m.add((String) k); }
  void n9(int k) { List<Object> m = new ArrayList<>(); m.add(k > 0 ? "a" : "b"); }
  void o1(int k) { List<Object> m = new ArrayList<>(); switch (k) { case 1: m.add("a"); break; default: m.add("b"); } }
  void o2(int k) { List<Object> m = new ArrayList<>(); assert k > 0; m.add("b"); }
  void o3(int k) { List<Object> m = new ArrayList<>(); String s = "a"; m.add(s); }
  void o4(String k) { List<Object> m = new ArrayList<>(); String s = k + "a"; m.add(s); }
  void o5(Object k) { List<Object> m = new ArrayList<>(); String s = "" + k; m.add(s); }
  void o6(int k) { List<Object> m = new ArrayList<>(); List<Object> n = new LinkedList<>(); m.add("a"); n.add("b"); }
  void o7(int k) { List<Object> m = new ArrayList<>(); k = 3; m.add(K); }
  void o8(int k) { List<Object> m = new ArrayList<>(); while (true) { m.add("a"); if (k > 3) break; k++; } }
  void o9() { try { List<Object> m = new ArrayList<>(); m.add("a"); } catch (OutOfMemoryError | StackOverflowError e) { int z = 1; } }
  void p1() { try { List<Object> m = new ArrayList<>(); m.add("a"); } catch (RuntimeException e) { throw e; } }
  void p2() { try { List<Object> m = new ArrayList<>(); m.add("a"); } catch (RuntimeException e) { e.printStackTrace(); } }
  void p3() { try { try { List<Object> m = new ArrayList<>(); m.add("a"); } catch (RuntimeException e) { } } catch (RuntimeException e) { } }
  void p4(Object o) { synchronized (o) { List<Object> m = new ArrayList<>(); m.add("a"); } }
  void p5() { { List<Object> m = new ArrayList<>(); m.add("a"); } }
  synchronized void p6() { List<Object> m = new LinkedList<>(); m.add("a"); }
  void p7() throws Exception { List<Object> m = new LinkedList<>(); m.add("a"); }
  public void p8() { List<Object> m = new LinkedList<>(); m.add("a"); }
  void p9() { List<Object> m; m = new LinkedList<>(); m.add("a"); }
  void q1() { List<Object> m = new LinkedList<>(); m.add("a"); m = new ArrayList<>(); m.add("b"); }
  void q2() { List<Object> m = new LinkedList<>(); m.add("a"); m = null; }
  void q3() { try { } finally { List<Object> m = new LinkedList<>(); m.add("a"); } }
  void q4() { List<Object> m = new LinkedList<>(5 > 3 ? List.of() : null); m.add("a"); }
  void q5() { List<Object> m = new ArrayList<>(5); m.add(new long[4]); }
  void q6(int k) { List<Object> m = new ArrayList<>(k); m.add(new long[k]); }
  void q7() { List<Object> m = new Vector<>(); while (true) m.add(new Object[4]); }
  void q8() { List<Object> m = new Vector<>(); while (true) m.add(new int[4][4]); }
  @Deprecated void q9() { List<Object> m = new LinkedList<>(); m.add("a"); }
}
class B extends A { @Override void q1() { List<Object> m = new LinkedList<>(); m.add("a"); } }
