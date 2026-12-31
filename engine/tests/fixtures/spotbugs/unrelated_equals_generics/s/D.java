package s;
import java.util.*;
import java.util.concurrent.*;
class Q { } class P { }
interface I { }
class CI implements I { }
class S1 { int v; public boolean equals(Object o){ String z = (String) o; return z.length()==v; } public int hashCode(){return v;} }
class S2 { int v; public boolean equals(Object o){ return o.getClass()==String.class; } public int hashCode(){return v;} }
class S3 { int v; public boolean equals(Object o){ return o instanceof CharSequence; } public int hashCode(){return v;} }
class S4 { int v; public boolean equals(Object o){ if (o instanceof S4) return ((S4)o).v==v; Object z = o; return z instanceof String; } public int hashCode(){return v;} }
class S5 { int v; public boolean equals(Object o){ String q = v>3?"a":"b"; Object w=q; return w instanceof String; } public int hashCode(){return v;} }
class S6 { int v; public boolean equals(Object o){ return String.class.isInstance(o); } public int hashCode(){return v;} }
class S7 { int v; public boolean equals(Object o){ return "x".equals(o); } public int hashCode(){return v;} }
class S8 { int v; public boolean equals(Object o){ return switch (o) { case String s -> true; default -> false; }; } public int hashCode(){return v;} }
class S9 { int v; public boolean equals(Object o){ return Arrays.asList(1).stream().anyMatch(x -> o instanceof String); } public int hashCode(){return v;} }
class S10 { int v; Object w; public boolean equals(Object o){ return w instanceof String; } public int hashCode(){return v;} }
class S11 { int v; public boolean equals(Object o){ if (o instanceof S11) return ((S11)o).v == v; if (o instanceof Integer) return ((Integer) o) == v; return false; } public int hashCode(){return v;} }
class D {
  boolean a1(S1 a, String b){ return a.equals(b); }
  boolean a2(S2 a, String b){ return a.equals(b); }
  boolean a3(S3 a, String b){ return a.equals(b); }
  boolean a4(S4 a, String b){ return a.equals(b); }
  boolean a5(S5 a, String b){ return a.equals(b); }
  boolean a6(S6 a, String b){ return a.equals(b); }
  boolean a7(S7 a, String b){ return a.equals(b); }
  boolean a8(S8 a, String b){ return a.equals(b); }
  boolean a9(S9 a, String b){ return a.equals(b); }
  boolean a10(S10 a, String b){ return a.equals(b); }
  boolean a11(S11 a, int b){ return a.equals(b); }
  boolean b1(List<Q[]> a, List<P[]> b){ return a.equals(b); }
  boolean b2(List<Q[]> a, List<Q[]> b){ return a.equals(b); }
  boolean b3(List<Object[]> a, List<Q[]> b){ return a.equals(b); }
  boolean b4(ArrayList<Q> a, LinkedList<Q> b){ return a.equals(b); }
  boolean b5(HashSet<Q> a, TreeSet<Q> b){ return a.equals(b); }
  boolean b6(HashMap<Q,Q> a, TreeMap<Q,Q> b){ return a.equals(b); }
  boolean b7(HashSet<Q> a, ArrayDeque<Q> b){ return a.equals(b); }
  boolean b8(ArrayDeque<Q> a, PriorityQueue<Q> b){ return a.equals(b); }
  boolean b9(ArrayDeque<Q> a, ArrayDeque<P> b){ return a.equals(b); }
  boolean b10(List<Q> a, Vector<P> b){ return a.equals(b); }
  boolean b11(ArrayDeque<Q> a, I b){ return a.equals(b); }
  boolean b12(ArrayList<Q> a, Runnable b){ return a.equals(b); }
  boolean b13(StringBuilder a, Runnable b){ return a.equals(b); }
  boolean b14(Date a, Runnable b){ return a.equals(b); }
  boolean b15(Date a, CharSequence b){ return a.equals(b); }
  boolean b16(Date a, I b){ return a.equals(b); }
  boolean b17(CopyOnWriteArrayList<Q> a, ArrayList<P> b){ return a.equals(b); }
  boolean b18(Object[][] a, int[][] b){ return a.equals(b); }
  boolean b19(Object[] a, int[][] b){ return a.equals(b); }
  boolean b20(int[][] a, Object[] b){ return a.equals(b); }
  boolean b21(Object[][] a, String[] b){ return a.equals(b); }
  boolean b22(CI[] a, I[] b){ return a.equals(b); }
  boolean b23(I[] a, Q[] b){ return a.equals(b); }
  boolean b24(Integer[] a, int[] b){ return a.equals(b); }
  boolean b25(Cloneable[] a, int[][] b){ return a.equals(b); }
  boolean b26(Map.Entry<String,Q> a, Map<String,Q> b){ return a.equals(b); }
  boolean b27(Set<Map.Entry<String,Q>> a, Set<Map.Entry<String,P>> b){ return a.equals(b); }
  boolean b28(List<Class<Q>> a, List<Class<P>> b){ return a.equals(b); }
  boolean b29(List<Optional<Q>> a, List<Q> b){ return a.equals(b); }
  boolean b30(List<String> a, List<Integer>[] b){ return a.equals(b); }
  boolean c1(){ List<String> a = new ArrayList<>(); List<Integer> b = new ArrayList<>(); return a.equals(b); }
  boolean c2(){ List<String> a = new ArrayList<String>(); Set<Integer> b = new HashSet<Integer>(); return a.equals(b); }
  List<String> fa; Set<Integer> fb; List<Integer> fc = new ArrayList<>();
  boolean c3(){ return fa.equals(fb); }
  boolean c4(){ return fa.equals(fc); }
  List<String> ga(){ return fa; } Set<Integer> gb(){ return fb; } List<Integer> gc(){ return fc; }
  boolean c5(){ return ga().equals(gb()); }
  boolean c6(){ return ga().equals(gc()); }
  boolean c7(){ List<String> x = ga(); List<Integer> y = gc(); return x.equals(y); }
  boolean c8(Map<String,Q> m, String k){ return m.keySet().equals(k); }
  boolean c9(Map<String,Q> m, Set<Integer> k){ return m.keySet().equals(k); }
  boolean c10(Map<String,Q> m, Set<Integer> k){ Set<String> z = m.keySet(); return z.equals(k); }
  boolean c11(Object m, Set<Integer> k){ return ((Set<String>) m).equals(k); }
  boolean c12(Map<String,List<Q>> m, List<P> k){ return m.get("").equals(k); }
  boolean c13(Map<String,List<Q>> m, List<P> k){ for (List<Q> z : m.values()) if (z.equals(k)) return true; return false; }
  boolean c14(Set<Integer> k){ return Arrays.asList("a","b").equals(k); }
  boolean c15(Set<Integer> k){ return Collections.<String>emptyList().equals(k); }
  boolean c16(Map<String,Q> m, Map<Integer,Q> n){ return m.keySet().equals(n.keySet()); }
  boolean c17(Map<String,Q> m, Map<Integer,P> n){ return m.values().equals(n.values()); }
  boolean c18(Map<String,Q> m, Map<Integer,P> n){ return m.entrySet().equals(n.entrySet()); }
  boolean c19(List<Integer> k){ return List.of("a").equals(k); }
  static final Object LOCK = new Object();
  boolean c20(P p){ return LOCK.equals(p); }
  boolean c21(P p){ Object o = "x"; return o.equals(p); }
  boolean c22(P p){ Object o = fa; return o.equals(p); }
  Object fo = "s";
  boolean c23(P p){ return fo.equals(p); }
  private final Object fp = new Q();
  boolean c24(P p){ return fp.equals(p); }
  boolean c25(Object p, Q q){ if (p instanceof P && p.equals(q)) return true; return false; }
  boolean c26(Object p, Q q){ if (p instanceof P pp && pp.equals(q)) return true; return false; }
  boolean c27(Object p, Q q){ return ((P)p).equals(q); }
  boolean c28(P p){ return p.getClass().equals(p); }
  boolean c29(P p){ return p.toString().equals(p); }
  boolean c30(E e, String n){ return e.equals(n); }
  boolean c31(E e, String n){ return n.equals(e); }
  boolean c32(E e, String n){ return e.toString().equals(n); }
  boolean c33(int e, Long n){ return n.equals(e); }
  boolean c34(int e, long n){ return Integer.valueOf(e).equals(n); }
  boolean c35(UUID e, String n){ return e.equals(n); }
  boolean c36(String e, UUID... n){ return e.equals(n[0]); }
  boolean c37(String e, UUID... n){ return e.equals(n); }
  enum E { A }
}
