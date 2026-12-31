package s;
import java.util.*;
import java.util.concurrent.*;
class P { } class Q { } interface I { } class CI implements I { }
class H {
  boolean b1(LinkedHashMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b2(WeakHashMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b3(IdentityHashMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b4(NavigableMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b5(SortedMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b6(ConcurrentSkipListMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b7(AbstractMap<P,P> a, Q b){ return a.containsKey(b); }
  boolean b8(TreeMap<P,P> a, Q b){ return a.containsKey(b); }
  static class Om<K,V> extends HashMap<K,V> { } static class Ob<K> extends HashMap<K,String> { } static class Os<K,V> extends HashSet<K> { } static class Ox<K> extends HashSet<String> { }
  static class Ov<K> extends AbstractCollection<K> { public Iterator<K> iterator(){ return null; } public int size(){ return 0; } }
  boolean b9(Om<P,P> a, Q b){ return a.containsKey(b); }
  Object b10(Om<P,P> a, Q b){ return a.get(b); }
  boolean b11(Ob<P> a, Q b){ return a.containsKey(b); }
  boolean b12(Os<P,P> a, Q b){ return a.contains(b); }
  boolean b13(Ox<P> a, Q b){ return a.contains(b); }
  boolean b14(Ox<P> a, P b){ return a.contains(b); }
  boolean b15(Ov<P> a, Q b){ return a.contains(b) || a.remove(b); }
  boolean b16(ArrayDeque<P> a, Q b){ return a.contains(b); }
  boolean b17(PriorityQueue<P> a, Q b){ return a.contains(b); }
  boolean b18(LinkedBlockingQueue<P> a, Q b){ return a.contains(b); }
  boolean b19(CopyOnWriteArrayList<P> a, Q b){ return a.contains(b); }
  boolean b20(ConcurrentSkipListSet<P> a, I b){ return a.contains(b); }
  boolean b21(Os<P,P> a, List<Q> b){ return a.containsAll(b); }
  boolean b22(Ov<P> a, I b){ return a.contains(b); }
  boolean b23(HashMap<P,P> a, Q b){ return a.remove(b, b); }
  boolean b24(ConcurrentHashMap<P,P> a, Q b){ return a.remove(b, b); }
  boolean b25(Map<P,P> a, Q b){ return a.remove(b, b); }
  boolean b26(Stack<P> a, Q b){ return a.search(b) > 0 || a.contains(b); }
  boolean b27(HashMap<P,P> a, Q b){ return a.keySet().contains(b) || a.values().contains(b) || a.entrySet().contains(b); }
  boolean b28(List<P> a, Q b){ return a.subList(0, 1).contains(b); }
  boolean b29(Os<P,P> a, Q b){ return a.equals(new HashSet<Q>()); }
  boolean b30(Map<P, List<Q>> a, List<P> b){ return a.containsValue(b); }
  boolean b31(List<Object[]> a, Q b){ return a.contains(b); }
  boolean b34(List<Class<?>> a, String b){ return a.contains(b); }
  boolean b35(List<Class<?>> a, Class<P> b){ return a.contains(b); }
  boolean b36(List<Class<P>> a, Class<Q> b){ return a.contains(b); }
  boolean b37(List<? super P> a, Q b){ return a.contains(b); }
  boolean b38(List<List<? extends P>> a, List<Q> b){ return a.contains(b); }
  boolean b39(List<List<?>> a, List<Q> b){ return a.contains(b); }
  boolean b40(Collection<P> a, Collection<?> b){ return a.containsAll(b); }
  boolean b41(Collection<P> a, Collection<? extends Q> b){ return a.containsAll(b); }
  boolean b42(Collection<P> a, Collection b){ return a.containsAll(b); }
  boolean b43(Set<P> a, List<Object> b){ return a.containsAll(b); }
  boolean b44(Set<P> a, Os<Q,Q> b){ return a.containsAll(b); }
  boolean b45(Set<P> a, HashSet<Q> b){ return a.containsAll(b); }
  boolean b46(Map<P,P> a, HashMap<P,P> b){ return a.keySet().removeAll(b.keySet()) || a.keySet().removeAll(b.values()); }
  boolean b47(Set<P> a, Q b){ return a.stream().anyMatch(b::equals); }
  boolean b48(Set<P> a, Q b){ return a.stream().anyMatch(x -> x.equals(b)); }
  boolean b49(Set<I> a, Set<P> b){ return a.containsAll(b); }
  boolean b50(Set<P> a, Q b){ return a.add(null) && a.contains((Object) b); }
  void c1(List<P> a){ a.forEach(p -> { if (a.contains("x")) return; }); }
  static class In extends ArrayList<P> { boolean q(Q b){ return contains(b) || this.contains(b) || super.contains(b) || contains(this) || removeAll(this); } }
  static class Ig<T> extends ArrayList<T> { boolean q(Q b){ return contains(b) || contains(this) || this.removeAll(this); } }
  boolean c2(List<P> a, List<P> b){ return (a == null ? b : a).contains("x"); }
  boolean c3(Object a){ return ((List<P>) a).contains("x"); }
  boolean c4(Object a){ List<P> z = (List<P>) a; return z.contains("x"); }
  boolean c5(List<P> a){ var z = a; return z.contains("x"); }
  boolean c6(){ var z = new ArrayList<P>(); return z.contains("x"); }
  boolean c7(){ return new ArrayList<P>().contains("x"); }
  static final Set<P> S = new HashSet<>(); static final Set<P> W = Set.of(); static final Set<P> U = Collections.unmodifiableSet(S);
  boolean c8(){ return S.contains("x") || W.contains("x") || U.contains("x"); }
  static final Set<I> EM = Collections.emptySet(); final Set<I> NN = new TreeSet<I>();
  boolean c9(){ return EM.contains("x") || NN.contains("x") || this.NN.contains(new Q()); }
  boolean d1(Collection a){ return a.containsAll(a) || a.retainAll(a) || a.removeAll(a) || a.addAll(a); }
  boolean d2(H a, H b){ return a.NN.containsAll(b.NN) || a.NN.containsAll(a.NN); }
  boolean d3(ArrayList<Object> a){ Object o = a; return a.contains(o) || a.remove(o); }
  boolean d4(Vector<Object> a){ return a.contains(a) || a.indexOf(a, 1) > 0 || a.removeElement(a); }
  boolean d5(Map<Object,Object> a){ a.put(a, a); a.remove(a); return a.remove(a, a) || a.keySet().contains(a); }
  boolean d6(Hashtable<Object,Object> a){ return a.contains(a); }
  boolean d7(Os<P,P> a){ return a.contains(a); }
  boolean d8(ArrayDeque<Object> a){ return a.contains(a) || a.removeFirstOccurrence(a) || a.offer(a); }
}
