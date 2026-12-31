package p;
import java.util.*;
import java.util.function.*;
import java.util.stream.*;
class D {
  static List<String> names() { return new ArrayList<>(); }
  boolean f7a(Map<String, List<String>> m, String s) {
    boolean a = m.values().contains(s);
    boolean b = m.containsValue(s);
    return a | b; }
  boolean a1() { List l = names(); return l.contains(3); }
  boolean a2() { var l = names(); return l.contains(3); }
  boolean a3(boolean c) { List l = names(); if (c) l = new ArrayList(); return l.contains(3); }
  boolean a4(boolean c) { List l = c ? names() : null; return l.contains(3); }
  boolean a5() { List<?> l = names(); return l.contains(3); }
  boolean a6() { Collection l = names(); while (l.size() > 1) { l = names(); } return l.contains(3); }
  boolean a7() { Object o = names(); return ((List) o).contains(3); }
  boolean a8() { Object o = names(); return ((List<Integer>) o).contains(3); }
  boolean a9(Object o) { return o instanceof List<?> l && l.contains(3); }
  boolean b1() { List l; try { l = names(); } catch (RuntimeException e) { l = null; } return l.contains(3); }
  boolean b2() { List l = names(); try { l.clear(); } finally { l.contains(3); } return l.contains(4); }
  boolean b3() { List l = names(); Predicate<Object> p = x -> l.contains(3); return p.test(l); }
  boolean b4() { List<String> l = names(); Predicate<Object> p = x -> l.contains(3); return p.test(l); }
  boolean b5() { return names().stream().map(String::length).collect(Collectors.toList()).contains("a"); }
  boolean b6() { return names().stream().map(String::length).toList().contains("a"); }
  boolean b7() { return new HashSet<>(names()).contains(1) || Set.copyOf(names()).contains(1) || Collections.unmodifiableList(names()).contains(1); }
  boolean b8(Map<String, Set<Integer>> m) { return m.computeIfAbsent("a", k -> new HashSet<>()).contains("x") || m.getOrDefault(3, Set.of()).contains("y"); }
  boolean b9(Map<String, Set<Integer>> m) { for (Map.Entry<String, Set<Integer>> e : m.entrySet()) if (e.getValue().contains(e.getKey())) return true; return false; }
  boolean c1(Map<String, Set<Integer>> m) { for (Object e : m.keySet()) if (m.containsKey(e) && m.values().contains(e)) return true; return false; }
  boolean c2(Map<String, Set<Integer>> m) { Object v = m.get("a"); return v.equals("b"); }
  boolean c3(Map<String, Integer> m) { Object v = m.get("a"); return v.equals("b"); }
  boolean c4(String s) { Object v = s; return v.equals(3); }
  boolean c5(boolean c, String s, Integer i) { Object v = c ? s : i; return v.equals(3); }
  boolean c6(boolean c, String s, Integer i) { Object v = s; if (c) v = i; return v.equals(3); }
  boolean c7(Integer i) { Object v = i; return "a".equals(v); }
  boolean c8(Integer i) { Object[] v = {i, "a"}; return "a".equals(v[0]); }
  boolean c9(Integer[] v) { return "a".equals(v[0]) || v[0].equals("b"); }
  private Object fo = "x"; private Object fi; { fi = 3; }
  boolean d1() { return fo.equals(3) || fi.equals("x"); }
  final Object ff = "x"; boolean d2() { return ff.equals(3); }
  boolean d3(StringBuilder a, StringBuffer b) { return a.equals(b) || a.equals("x") || "x".contentEquals(a); }
  <T extends Enum<T>> boolean d4(T a, String b) { return a.equals(b) || b.equals(a); }
  <T> boolean d5(T a, String b, List<T> l) { return a.equals(b) || b.equals(a) || l.contains(b); }
  boolean d6(Supplier<String> s) { return s.equals("a") || s.get().equals(3); }
  boolean d7(Iterable<String> a, List<Integer> b) { return a.equals(b); }
  boolean d8(ArrayList<String> a, LinkedList<String> b, HashSet<String> c, TreeSet<String> d) { return a.equals(b) || c.equals(d) || a.equals(c); }
  boolean d9(Map<String, String> a, HashMap<String, Integer> b, Collection<String> c) { return a.equals(b) || a.equals(c) || a.keySet().equals(c); }
  boolean e1(Number n, String s, Integer i, java.math.BigDecimal d) { return n.equals(s) || n.equals(i) || d.equals(i) || d.equals(0) || n.equals(d); }
  boolean e2(java.util.concurrent.atomic.AtomicInteger n, Integer i) { return n.equals(i) || n.equals(3); }
  boolean e3(Locale n, java.util.regex.Pattern i) { return n.equals("en") || i.equals("x"); }
  boolean e4(Class<String> n, Class<Integer> i) { return n.equals(i); }
  boolean e5(Map<Class<?>, String> n, Class<Integer> i, String s) { return n.containsKey(i) || n.containsKey(s) || n.get(s) != null; }
  boolean e6(String s) { return s.toLowerCase().equals(Locale.ROOT) || s.trim().equals(s.length()) || s.equals(s.chars()); }
  boolean e7(int a, long b, char c, Integer x) { return Objects.equals(a, b) || Objects.equals(c, 'x') || Objects.equals(c, "x") || Objects.equals(x, b); }
  boolean e8(Integer x, Long y, boolean c) { return Objects.equals(c ? x : y, 3) ; }
  boolean e9(Set<Long> s) { return s.contains(1) || s.contains(1L) || s.remove(new Integer(3)); }
  boolean f1(Set<Long> s, int i) { return s.stream().filter(q -> q.equals(i)).findAny().isPresent() || s.stream().anyMatch(Integer.valueOf(3)::equals); }
  void f2(List<String> l) { new Thread() { public void run() { l.contains(3); l.contains(l); } }.start(); class Loc { boolean z(Set<Loc> s, String q) { return s.contains(q); } } }
  static final Set<String> ST = Set.of("a"); static boolean f3 = ST.contains(3); boolean f4 = ST.contains(4L);
  D() {} D(int i) { this(); ST.contains('c'); }
}
