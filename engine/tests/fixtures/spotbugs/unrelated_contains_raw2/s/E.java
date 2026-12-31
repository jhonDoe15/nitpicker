package s;
import java.util.*;
class E {
  static List<Integer> ints() { return new ArrayList<>(); }
  static List<String> strs() { return new ArrayList<>(); }
  static Map<String, List<String>> ml() { return new HashMap<>(); }
  boolean t; Object ob;
  boolean c01() { var o = ml().get("a"); return o.contains(3); }
  boolean c02() { Object o = ml().get("a"); return ints().contains(o); }
  boolean c03() { return ints().contains(ml().get("a")); }
  boolean c04() { return ml().get("a").contains(3); }
  boolean c05() { List o = ml().get("a"); return o.contains(3); }
  boolean c06() { List<Integer> o = (List) ml().get("a"); return o.contains("a"); }
  boolean c07() { for (List o : ml().values()) if (o.contains(3)) return true; return false; }
  boolean c08() { for (Object o : ml().values()) if (o.equals(3)) return true; return false; }
  boolean c09() { List l = null; for (int i = 0; i < 3; i++) { if (l != null && l.contains(3)) return true; l = strs(); } return false; }
  boolean c10() { List l = null; for (int i = 0; i < 3; i++) { if (l != null && l.contains(3)) return true; l = t ? strs() : ints(); } return false; }
  boolean c11() { List l = null; do { l = strs(); } while (l.contains(3)); return false; }
  boolean c12() { List l = null; try { l = strs(); } catch (RuntimeException e) { l = ints(); } return l.contains(3); }
  boolean c13() { List l = null; try { l = strs(); l = ints(); } catch (RuntimeException e) { return l.contains(3); } return false; }
  boolean c14() { List l = null; try { l = strs(); hashCode(); } catch (RuntimeException e) { return l.contains(3); } return false; }
  boolean c15(List p) { List l = p; try { l = strs(); hashCode(); } catch (RuntimeException e) { return l.contains(3); } return false; }
  boolean c16() { Object o = "a"; for (Object x : new String[] {"b"}) { if (x == o) return true; } return false; }
  boolean c17(String[] p) { for (Object x : p) { if (x == ob) return true; if (x == p[0]) return true; } return false; }
  boolean c18(Integer[] p, Integer q) { for (Object x : p) { if (x == q) return true; } return false; }
  boolean c19(Boolean[] p, Boolean q) { for (Object x : p) { if (x == q) return true; } return false; }
  boolean c20(List<Integer> p, Integer q) { for (Object x : p) { if (x == q) return true; } return false; }
  boolean c21(List<Integer> p, Integer q) { for (Integer x : p) { if (x == q) return true; } return false; }
  boolean c22(List<String> p, String q) { for (Object x : p) { if (x == q) return true; } return false; }
  boolean c23(Map<String, Integer> p, Integer q) { Object x = p.get("a"); return x == q; }
  boolean c24(Object[] p, Integer q) { Object x = p[0]; return x == q; }
  boolean c25(Integer[] p, Integer q) { Object[] r = p; return r[0] == q; }
  boolean c26(String[] p, String q) { Object[] r = p; return r[0] == q; }
  boolean c27(List<String> p) { Collection<Integer> c = (Collection) p; return c.contains("a"); }
  boolean c28(List<String> p) { Collection<?> c = p; for (Object o : c) if (ints().contains(o)) return true; return false; }
  boolean c29() { try (AutoCloseable a = null) { List l = strs(); return l.contains(3); } catch (Exception e) { return false; } }
  boolean c30(Object p) { if (p instanceof List l) { l = strs(); return l.contains(3); } return false; }
  boolean c31() { List l = strs(); if (l instanceof ArrayList a) { return a.contains(3); } return false; }
  boolean c32() { List l = switch (hashCode()) { case 1 -> strs(); default -> strs(); }; return l.contains(3); }
  boolean c33() { List l; switch (hashCode()) { case 1 -> l = strs(); default -> l = strs(); } return l.contains(3); }
  <T> boolean c34(List<T> p) { List l = p; return l.contains(3); }
  <T extends String> boolean c35(List<T> p) { List l = p; return l.contains(3); }
  boolean c36(List<String>[] p) { for (List l : p) if (l.contains(3)) return true; return false; }
  boolean c37(List<String>[] p) { List l = p[0]; return l.contains(3); }
  boolean c38() { List l = strs(); List k = this.<List>id(l); return k.contains(3); }
  <T> T id(T t) { return t; }
}
