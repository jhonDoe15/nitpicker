package s;
import java.util.*;
import java.util.concurrent.*;
class P { } class Q { } class PS extends P { } interface I { } class CI implements I { } final class F { }
class G {
  boolean a1(List<String> a, Integer b){ return a.contains(b); }
  boolean a2(Collection<P> a, Q b){ return a.contains(b); }
  boolean a3(Collection<P> a, PS b){ return a.contains(b); }
  boolean a4(Collection<PS> a, P b){ return a.contains(b); }
  boolean a5(Set<P> a, Object b){ return a.contains(b); }
  boolean a6(Set<P> a, I b){ return a.contains(b); }
  boolean a7(Set<F> a, I b){ return a.contains(b); }
  boolean a8(Set<I> a, P b){ return a.contains(b); }
  boolean a9(Set<I> a, Runnable b){ return a.contains(b); }
  boolean a10(List<P> a, Q b){ return a.remove(b); }
  boolean a11(List<String> a, int b){ return a.contains(b); }
  int a12(List<P> a, Q b){ return a.indexOf(b); }
  int a13(List<P> a, Q b){ return a.lastIndexOf(b); }
  boolean a14(Map<P,P> a, Q b){ return a.containsKey(b); }
  boolean a15(Map<P,P> a, Q b){ return a.containsValue(b); }
  Object a16(Map<P,P> a, Q b){ return a.get(b); }
  Object a17(Map<P,P> a, Q b){ return a.remove(b); }
  boolean a18(List<P> a, List<Q> b){ return a.containsAll(b); }
  boolean a19(List<P> a, List<Q> b){ return a.removeAll(b); }
  boolean a20(List<P> a, List<Q> b){ return a.retainAll(b); }
  boolean a21(List<P> a, Set<Q> b){ return a.equals(b); }
  boolean a22(ArrayList<P> a, Q b){ return a.contains(b); }
  boolean a23(HashMap<P,P> a, Q b){ return a.containsKey(b); }
  Object a24(HashMap<P,P> a, Q b){ return a.get(b); }
  boolean a25(ConcurrentHashMap<P,P> a, Q b){ return a.contains(b); }
  boolean a26(ConcurrentMap<P,P> a, Q b, P c){ return a.remove(b, c); }
  boolean a27(ConcurrentMap<P,P> a, Q b, P c){ return a.remove(c, b); }
  Object a28(Map<P,P> a, Q b){ return a.getOrDefault(b, null); }
  boolean a29(Hashtable<P,P> a, Q b){ return a.contains(b); }
  boolean a30(Vector<P> a, Q b){ return a.contains(b); }
  boolean a31(Vector<P> a, Q b){ return a.removeElement(b); }
  int a32(Vector<P> a, Q b){ return a.indexOf(b, 1); }
  boolean a33(Queue<P> a, Q b){ return a.contains(b); }
  boolean a34(Deque<P> a, Q b){ return a.removeFirstOccurrence(b); }
  boolean a35(TreeSet<P> a, Q b){ return a.contains(b); }
  boolean a36(List<P> a, String b){ return a.contains(b); }
  boolean a37(List<P> a, String[] b){ return a.contains(b); }
  boolean a38(List<P[]> a, P b){ return a.contains(b); }
  boolean a39(List<int[]> a, int[] b){ return a.contains(b); }
  boolean a40(List<String[]> a, String[] b){ return a.contains(b); }
  boolean a41(List<Long> a, int b){ return a.contains(b); }
  boolean a42(List<? extends P> a, Q b){ return a.contains(b); }
  boolean a43(List<?> a, Q b){ return a.contains(b); }
  boolean a44(List a, Q b){ return a.contains(b); }
  <T> boolean a45(List<T> a, Q b){ return a.contains(b); }
  <T extends P> boolean a46(List<T> a, Q b){ return a.contains(b); }
  boolean a47(List<List<P>> a, List<Q> b){ return a.contains(b); }
  boolean a48(List<List<P>> a, Set<P> b){ return a.contains(b); }
  boolean a49(List<List<P>> a, P b){ return a.contains(b); }
  boolean a50(Map<String,String> a, Integer b){ return a.keySet().contains(b); }
  boolean a51(Map<String,String> a, Integer b){ return a.values().contains(b); }
  boolean a52(Map<String,List<String>> a, Integer b){ return a.get("x").contains(b); }
  List<String> f; Map<String,P> fm = new HashMap<>();
  boolean a53(Integer b){ return f.contains(b); }
  boolean a54(Integer b){ return fm.containsKey(b); }
  boolean a55(Integer b){ List<String> l = new ArrayList<>(); l.add(""); return l.contains(b); }
  boolean a56(Integer b){ List<String> l = new ArrayList<String>(); l.add(""); return l.contains(b); }
  List<String> m(){ return f; }
  boolean a57(Integer b){ return m().contains(b); }
  boolean a58(Integer b){ return Arrays.asList("a").contains(b); }
  boolean a59(List<String> a){ return a.contains(new StringBuilder("x")); }
  boolean a60(List<CharSequence> a, String s){ return a.contains(s); }
  boolean a61(List<String> a, CharSequence s){ return a.contains(s); }
  boolean a62(List<String> a){ return a.contains(null); }
  boolean a63(List<String> a, char c){ return a.contains(c); }
  boolean a64(Collection<Map.Entry<P,Q>> a, Map.Entry<Q,P> c){ return a.contains(c); }
  boolean a65(EnumSet<E1> a, E2 c){ return a.contains(c); }
  boolean a66(EnumMap<E1,P> a, E2 c){ return a.containsKey(c); }
  boolean a67(List<P> a, Q[] b){ return a.removeAll(Arrays.asList(b)); }
  boolean a68(List<P> a, List<Q> b){ return Collections.disjoint(a, b); }
  int a69(List<P> a, Q b){ return Collections.frequency(a, b); }
  boolean a70(List<P> a, List<Q> b){ return a.contains(b); }
  boolean a71(List<P> a, List<P> b){ return a.contains(b); }
  boolean a72(Map<P,P> a, Collection<Q> b){ return a.keySet().removeAll(b); }
  boolean b1(List<P> a){ return a.contains(a); }
  boolean b2(List<P> a){ return a.containsAll(a); }
  boolean b3(List<P> a){ return a.removeAll(a); }
  boolean b4(List<P> a){ return a.retainAll(a); }
  boolean b5(List<Object> a){ return a.contains(a); }
  boolean b6(List<P> a){ return a.remove(a); }
  boolean b7(Collection a){ return a.contains(a); }
  boolean b8(Map<Object,Object> a){ return a.containsKey(a); }
  boolean b9(Map<Object,Object> a){ return a.containsValue(a); }
  Object b10(Map<Object,Object> a){ return a.get(a); }
  boolean b11(List<P> a){ return a.equals(a); }
  boolean b12(){ return f.removeAll(f); }
  boolean b13(){ return this.f.containsAll(this.f); }
  boolean b14(List<P> a){ List<P> b = a; return a.removeAll(b); }
  boolean b15(){ return m().containsAll(m()); }
  boolean b16(Map<P,P> a){ return a.keySet().removeAll(a.keySet()); }
  boolean b17(HashSet<P> a){ return a.removeAll(a); }
  int b18(List<Object> a){ return a.indexOf(a); }
  int b19(List<Object> a){ return a.lastIndexOf(a); }
  boolean b20(List a){ return a.removeAll(a); }
  boolean b21(List<Object> a){ return a.add(a); }
  boolean b22(List a){ return a.addAll(a); }
  enum E1 { A } enum E2 { A }
}
