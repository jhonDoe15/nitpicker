package p;
import java.util.*;
class F {
  boolean m1(boolean c) { Object v = c ? "x" : Integer.valueOf(5); return v.equals(5); }
  boolean m2(boolean c, Integer i) { Object v; if (c) { v = "a"; } else { v = i; } return i.equals(v); }
  boolean m3(int k, Long l) { Object v = switch (k) { case 1 -> "a"; case 2 -> l; default -> 3; }; return v.equals(l); }
  boolean m4(boolean c, Long l) { Comparable<?> v = c ? "a" : l; return v.equals(l); }
  boolean m5(List<Object> in, Long l) { Object last = ""; for (Object o : in) { if (last.equals(l)) return true; last = o; } return false; }
  boolean m6(Map<String, Object> in, Long l) { Object last = "none"; if (in.containsKey("a")) last = in.get("a"); return last.equals(l); }
  boolean m7(Map<String, Object> in, Long l) { Object last = in.get("a"); if (last == null) last = "none"; return last.equals(l) || Objects.equals(last, l); }
  boolean m8(Map<String, Object> in, Long l) { Object last = in.get("a"); if (last == null) last = ""; return in.containsValue(last) || new HashSet<Long>().contains(last); }
  boolean m9(Object o, List<Integer> l) { Object k = o instanceof String ? o : 3; return l.contains(k); }
  boolean n1(boolean c, String s, Integer i, List<Integer> l) { Object k = c ? s : i; return l.contains(k); }
  boolean n2(Object o, Integer i) { Object k; try { k = o.toString(); } catch (RuntimeException e) { k = i; } return k.equals(i); }
  boolean n3(Object o, Integer i) { Object k = o.toString(); k = i; return k.equals(3); }
  boolean n4(Object o, Integer i) { Object k = i; while (k.hashCode() > 1) { if (k.equals("done")) return true; k = "done"; } return false; }
  boolean n5(Object o, Integer i) { Object k = "s"; do { if (k.equals(i)) return true; k = i; } while (o != null); return false; }
  private Object fi; { fi = 3; } boolean d0() { return fi.equals("x"); }
  private Object fo = 3; boolean d1() { return fo.equals("x"); }
  private Object fq = Integer.valueOf(3); boolean d2() { return fq.equals("x"); }
  private Object fu = "s"; void set(Object o) { fu = o; } boolean d3() { return fu.equals(4); }
  private Object fv = "s"; void setv(Integer o) { fv = o; } boolean d4() { return fv.equals(4); }
  Object pk = "s"; boolean d5() { return pk.equals(4); }
  private final Object[] ar = {"s"}; boolean d6() { return ar[0].equals(4); }
  private List fl = new ArrayList<String>(); boolean d7() { return fl.contains(4); }
  private Object f8; F(String s) { f8 = s; } F(Integer s) { f8 = s; } boolean d8() { return f8.equals(4); }
}
