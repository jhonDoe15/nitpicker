package p;
import java.util.*;
import java.util.concurrent.*;
class B {
  enum E { X, Y } enum F { Z }
  static class Base {} static class Sub extends Base {} static class Sib extends Base {}
  static class MyList extends ArrayList<String> { boolean c() { return contains(3); } boolean d() { return this.contains(3); } void e() { removeAll(this); } }
  static class MyMap<V> extends HashMap<String, V> { boolean c() { return containsKey(3); } }
  static class Sw<V, K> extends HashMap<K, V> {}
  static class GL<T> extends ArrayList<T> {}
  boolean a1(MyList l) { return l.contains(3); }
  Object a2(MyMap<Integer> l) { return l.get(3); }
  Object a3(Sw<String, Integer> l) { return l.get("x"); }
  boolean a4(GL<String> l) { return l.contains(3); }
  boolean a5(EnumMap<E, String> l) { return l.containsKey(F.Z); }
  boolean a6(EnumSet<E> l) { return l.contains(F.Z); }
  boolean a7(Set<E> l) { return l.contains("X"); }
  Object a8(Map<Long, String> l, int i) { return l.get(i); }
  Object a9(Map<Long, String> l) { return l.get(1) + l.remove(2); }
  boolean b1(List<Base> l, Sub s) { return l.contains(s); }
  boolean b2(List<Sub> l, Base s) { return l.contains(s); }
  boolean b3(List<Sub> l, Sib s) { return l.contains(s); }
  boolean b4(List<Integer> l, List<Long> m) { return l.containsAll(m) | l.removeAll(m) | l.retainAll(m); }
  boolean b5(List<Integer> l, Collection<?> m) { return l.containsAll(m); }
  boolean b6(List<Integer> l) { return l.containsAll(Arrays.asList("a", "b")) || l.removeAll(List.of("x")); }
  boolean b7(Set<String> l) { return l.contains(new StringBuilder()) || l.contains('c') || l.contains(null); }
  boolean b8(List<String[]> l, String s) { return l.contains(s); }
  boolean b9(List<String> l, String[] s) { return l.contains(s); }
  boolean c1(List<List<String>> l, String s) { return l.contains(s) || l.contains(List.of(3)) || l.contains(Set.of("a")); }
  Object c2(ConcurrentMap<String, Integer> l) { return l.remove("a", "b") || l.remove(1, 2); }
  Object c3(ConcurrentHashMap<String, Integer> l) { return l.contains("b") || l.remove("a", 2L); }
  Object c4(Map<String, Integer> l) { return l.remove("a", "b") ; }
  Object c5(Map<String, Integer> l) { return l.getOrDefault(1, 3); }
  Object c6(Hashtable<String, Integer> l) { return l.contains("b") || l.containsValue("c"); }
  Object c7(Vector<String> l) { return l.indexOf(3, 1) + l.lastIndexOf(4) ; }
  Object c8(Deque<String> l) { return l.removeFirstOccurrence(3) || l.removeLastOccurrence(3L) || l.remove(3); }
  Object c9(List<Integer> l) { short s = 1; return l.remove(3) + "" + l.remove((Object) "s") + l.remove((Object) s) + l.contains(s); }
  void d1(List<String> l, Set<Object> s) { l.removeAll(l); l.retainAll(l); l.containsAll(l); s.add(s); s.contains(s); s.remove(s); s.addAll(s); }
  List<Object> fld = new ArrayList<>(); Set<Object> g() { return null; }
  void d2() { fld.contains(fld); this.fld.remove(this.fld); g().contains(g()); fld.removeAll(this.fld); fld.add(fld); }
  void d3(Map<Object, Object> m) { m.containsKey(m); m.get(m); m.containsValue(m); m.remove(m); m.put(m, m); }
  boolean e1(List<? extends Number> l) { return l.contains("x"); }
  boolean e2(List<? super Integer> l) { return l.contains("x"); }
  <T> boolean e3(List<T> l) { return l.contains("x"); }
  <T extends Number> boolean e4(List<T> l) { return l.contains("x"); }
  boolean e5(List<Runnable> l, String s, Thread t) { return l.contains(s) || l.contains(t); }
  boolean e6(List<Runnable> l) { return l.contains((Runnable) () -> {}); }
  boolean e7(List<Object> l) { return l.contains(3); }
  boolean e8(List<Class<?>> l) { return l.contains(String.class) || l.contains("s"); }
  boolean e9(List<Class<String>> l, Class<Integer> k) { return l.contains(k); }
  boolean f1(Set<Integer> l, byte b, char c, long d) { return l.contains(b) || l.contains(c) || l.contains(d); }
  boolean f2(Properties p) { return p.contains(3) || p.containsKey(4) || p.get(5) != null; }
  boolean f3(Set<CharSequence> l, String s, StringBuilder b, Integer i) { return l.contains(s) || l.contains(b) || l.contains(i); }
  boolean f4(Set<UUID> l, String s) { return l.stream().map(UUID::toString).toList().contains(l.iterator().next()) || l.contains(s); }
  boolean f5(Set<Optional<String>> l, Optional<Integer> s) { return l.contains(s); }
  boolean f6(List<Map<String, Integer>> l, Map<Integer, String> s) { return l.contains(s); }
  boolean f7(Map<String, List<String>> m, String s) { return m.values().contains(s) || m.containsValue(s); }
  boolean f8(TreeMap<String, Integer> m) { return m.headMap("a").containsKey(3) || m.keySet().contains(3); }
}
