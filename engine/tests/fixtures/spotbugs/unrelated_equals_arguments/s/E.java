package s;
import java.util.*;
import java.util.concurrent.*;
class P { } class Q { } interface I { } class CI implements I { } final class F { } interface J { } class CJ implements J { }
class E {
  boolean a1(Number a, Comparable<Integer> b){ return a.equals(b); }
  boolean a2(AbstractList<P> a, Deque<P> b){ return a.equals(b); }
  boolean a3(Deque<P> a, List<P> b){ return a.equals(b); }
  boolean a4(Number a, CharSequence b){ return a.equals(b); }
  boolean a5(Map<P,F> a, Map<Q,I> b){ return a.equals(b); }
  boolean a6(Map<F,P> a, Map<I,Q> b){ return a.equals(b); }
  boolean a7(List<String[]> a, Integer[] b){ return a.contains(b); }
  boolean a9(String a, int b){ return a.equals(b); }
  boolean a10(List<String> a, int b){ return a.contains(b); }
  boolean a11(I a, J b){ return a.equals(b); }
  boolean a12(Serializ a, Cloneable b){ return a.equals(b); }
  static class Serializ implements java.io.Serializable { }
  static class OwnL extends ArrayList<P> { } static class OwnG<T> extends ArrayList<T> { } static class OwnM<A,B> extends HashMap<B,A> { }
  boolean a13(OwnL a, Q b){ return a.contains(b); }
  boolean a14(OwnG<P> a, Q b){ return a.contains(b); }
  boolean a15(OwnM<P,Q> a, P b){ return a.containsKey(b); }
  boolean a16(OwnM<P,Q> a, Q b){ return a.containsKey(b); }
  boolean a17(List<P> a, List<Q> b, String c){ return a.equals(b) || a.equals(c); }
  boolean a18(P a, Q b){ Object o = a; return o.equals(b); }
  boolean a19(P a, Q b, boolean c){ Object o = c ? a : null; return o.equals(b); }
  boolean a20(P a, Q b, boolean c){ Object o = c ? a : b; return o.equals(new F()); }
  boolean a21(Object a){ return a instanceof P && a.equals(new Q()); }
  boolean a22(Object a){ return a instanceof P p && p.equals(new Q()); }
  boolean a23(List<P> a){ for (P p : a) if (p.equals("x")) return true; return false; }
  boolean a24(List<P> a){ return a.get(0).equals("x"); }
  boolean a25(Map<String,P> a){ return a.get("k").equals("x"); }
  boolean a26(Map<String,P> a){ for (Map.Entry<String,P> e : a.entrySet()) if (e.getKey().equals(e.getValue())) return true; return false; }
  boolean a27(Map<String,P> a){ return a.entrySet().iterator().next().getValue().equals("x"); }
  boolean a28(Optional<P> a){ return a.get().equals("x"); }
  <T extends P> boolean a29(T a){ return a.equals("x"); }
  boolean a30(ThreadLocal<P> a){ return "x".equals(a.get()); }
  P gp(){ return null; } <T> T gt(){ return null; } List<P> gl(){ return null; }
  boolean a31(){ return "x".equals(gp()); }
  boolean a32(){ return "x".equals(gt()); }
  boolean a33(){ return "x".equals((P) gt()); }
  boolean a34(){ P p = gt(); return "x".equals(p); }
  boolean a35(){ return "x".equals(gl()); }
  boolean a36(){ return gl().equals(new ArrayList<Q>()); }
  boolean a37(){ List<Q> z = new ArrayList<Q>(); return gl().equals(z); }
  boolean a38(P... p){ return "x".equals(p); }
  boolean a39(P[] p){ return "x".equals(p[0]); }
  boolean a40(P[][] p){ return "x".equals(p[0]); }
  boolean a41(StringBuilder b){ return "x".equals(b.append("c")); }
  boolean a42(StringBuilder b){ return b.equals("x" + b); }
  boolean a43(int a, Integer b){ return Objects.equals(a, (long) b); }
  boolean a44(P a){ return a.getClass().equals("x"); }
  boolean a45(P a){ return a.getClass().equals(Q.class); }
  boolean a46(P a){ return a.equals(Q.class); }
  boolean a47(P a){ return "a".equals('a'); }
  boolean a48(List<P> a){ return a.stream().toList().contains(new Q()); }
  boolean a49(P a){ return List.of(a).contains(new Q()); }
  boolean a50(P a){ try { a.hashCode(); } catch (IllegalStateException | IllegalArgumentException e) { return e.equals("x"); } return false; }
  boolean a51(P a){ try { a.hashCode(); } catch (RuntimeException e) { return e.equals("x"); } return false; }
  P f; boolean a52(){ return f != null && f.equals("x"); }
  boolean a53(E o){ return o.f.equals("x"); }
  boolean a54(P a, Q b){ return b != null && b.equals(a) && a.equals(b); }
  void a55(List<P> a, Set<Q> q){ a.removeAll(q); a.remove(q.iterator().next()); }
  void a56(List<Integer> a, int i){ a.remove(i); a.remove((Object) "x"); a.remove(Long.valueOf(i)); }
  boolean a57(ConcurrentMap<String,P> a){ return a.values().contains("x"); }
  boolean a58(TreeMap<String,P> a){ return a.containsValue("x") && a.keySet().contains(1); }
  boolean a59(Iterator<P> a){ return a.next().equals("x"); }
  boolean a60(Collection<P> a, Collection<? super Q> b){ return a.equals(b) || b.contains("x"); }
}
