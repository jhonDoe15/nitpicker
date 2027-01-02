package shapes;
import java.util.*; import java.util.Map.Entry;
class P1 { int a; public int b; protected String c; private int d; static int e; final int f = 1; static final int G = 1; int h; Object i; public static int J; volatile int k; }
class C1 extends P1 { int a; public int b; protected String c; int d; static int e; final int f = 1; static final int G = 2; static int h; String i; public static int J; int k;
  int m() { return a + b + d + e + f + G + h + J + k; } }
class C2 extends P1 { private int a; int m() { return a; } }
class C3 extends C2 { int a = 3; int m() { return a; } }
class C4 extends C3 { int a = 3; }
class C5 extends java.io.FilterInputStream { java.io.InputStream in; C5() { super(null); } int m() { return in == null ? 1 : 2; } }
interface I1 { int Q = 1; }
class C6 implements I1 { int Q = 2; int m() { return Q; } }
class C7 extends P1 { int m(int a) { int b = a; return b; } }
class C8 extends P1 { int m() { int c = 1; int a = f; return c + a; } void n() { String a = "x"; System.out.println(a); int h = 1; System.out.println(h); } }
class C9 extends P1 { protected int a = 1; public int b = 1; int m() { return super.a + this.a + b; } class In { int a; int g() { return a; } } }
@Deprecated class C10 extends P1 { int a; int m() { return a; } }
class C11 extends P1 { int a; }
class C12 extends P1 { int a; void set() { a = 1; } }
class C13 extends P1 { int a; int m() { return a; } int z() { return super.a; } }
class C14 extends RuntimeException { static final long serialVersionUID = 1L; String detailMessage; String m() { return detailMessage; } }
class En { 
  void e1(Map<String, String> m, Set<Entry<String, String>> s) { s.addAll(m.entrySet()); }
  Object e2(Map<String, String> m) { return new HashSet<>(m.entrySet()); }
  Object e3(Map<String, String> m) { return new ArrayList<>(m.entrySet()); }
  Object e4(Map<String, String> m) { return new TreeSet<>(m.entrySet()); }
  Object e5(Map<String, String> m) { return new LinkedList<>(m.entrySet()); }
  Object e6(HashMap<String, String> m) { return new ArrayList<>(m.entrySet()); }
  Object e7(IdentityHashMap<String, String> m) { return new ArrayList<>(m.entrySet()); }
  Object e8(EnumMap<Thread.State, String> m) { return new ArrayList<>(m.entrySet()); }
  Object e9(Map<String, String> m, List<Entry<String, String>> l) { l.addAll(m.entrySet()); return l; }
  Object f1(Map<String, String> m, List<Entry<String, String>> l) { l.addAll(0, m.entrySet()); return l; }
  Object f2(Map<String, String> m) { Set<Entry<String, String>> q = m.entrySet(); return new HashSet<>(q); }
  Object f3(Map<String, String> m) { return new LinkedHashSet<>(m.entrySet()); }
  Object f4(Map<String, String> m) { return new HashSet<>(m.keySet()); }
  Object f5(Map<String, String> m) { return List.copyOf(m.entrySet()); }
  Object f6(Map<String, String> m) { return new ArrayDeque<>(m.entrySet()); }
  Object f7(Map<String, String> m) { return new PriorityQueue<>(m.entrySet()); }
  Object f8(Map<String, String> m) { return new Vector<>(m.entrySet()); }
  Object f9(TreeMap<String, String> m) { return new HashSet<>(m.entrySet()); }
  Object g1(Map<String, String> m) { Collection<Entry<String, String>> c = new HashSet<>(); c.addAll(m.entrySet()); return c; }
  Object g2(Map<String, String> m) { HashSet<Entry<String, String>> c = new HashSet<>(); c.addAll(m.entrySet()); return c; }
  Object g3(Map<String, String> m) { ArrayList<Entry<String, String>> c = new ArrayList<>(); c.addAll(m.entrySet()); return c; }
  Object g4(Map<String, String> m) { return new HashSet<Object>(m.entrySet()) { }; }
  Object g5(java.util.concurrent.ConcurrentMap<String, String> m) { return new HashSet<>(m.entrySet()); }
  Object g6(Map<String, String> m) { Object a = new HashSet<>(m.entrySet());
    Object b = new HashSet<>(m.entrySet()); return a == b; }
  Object g7(Properties m) { return new HashSet<>(m.entrySet()); }
  Object g8(LinkedHashMap<String, String> m) { return new HashSet<>(m.entrySet()); }
  Map<String,String> fm;
  Object g9() { return new HashSet<>(fm.entrySet()); }
  Object h1() { return new HashSet<>(this.fm.entrySet()); }
  Object h2(boolean b) { return new HashSet<>(b ? fm.entrySet() : fm.entrySet()); }
  void h3(Set<Object> s) { s.removeAll(fm.entrySet()); s.retainAll(fm.entrySet()); s.containsAll(fm.entrySet()); }
  static abstract class MyMap extends AbstractMap<String, String> { Object q() { return new HashSet<>(entrySet()); } }
}
