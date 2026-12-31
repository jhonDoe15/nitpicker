package s;
import java.util.*;
class B {
  static List<Integer> ints() { return new ArrayList<>(); }
  static List<String> strs() { return new ArrayList<>(); }
  static ArrayList<String> arr() { return new ArrayList<>(); }
  static Map<String, Long> map() { return new HashMap<>(); }
  static <T> List<T> gen(T t) { return null; }
  List<Integer> fld; List<String> sfld; List rawf; Object o;
  boolean t; Object ob;
  boolean a01(String s) { Object l = ints(); return ((List) l).contains(s); }
  boolean a02(String s) { Collection l = ints(); return l.contains(s); }
  boolean a03(String s) { List l = fld; return l.contains(s); }
  boolean a04(String s) { rawf = ints(); return rawf.contains(s); }
  boolean a05(String s, List<Integer> p) { List l = p; return l.contains(s); }
  boolean a06(String s, List<Integer> p) { List l = p; List m = l; return m.contains(s); }
  boolean a07(String s) { List l = t ? ints() : fld; return l.contains(s); }
  boolean a08(String s) { List l; if (t) l = ints(); else l = fld; return l.contains(s); }
  boolean a09(String s) { List l; if (t) l = ints(); else l = sfld; return l.contains(s); }
  boolean a10(String s) { List l = null; if (t) l = ints(); return l != null && l.contains(s); }
  boolean a11(String s) { List l = ints(); l = strs(); return l.contains(1); }
  boolean a12(String s) { List l = new ArrayList<Integer>(); return l.contains(s); }
  boolean a13(String s) { List l = ints(); while (t) { l = ints(); } return l.contains(s); }
  boolean a14(String s) { List l = ints(); Runnable r = () -> l.contains(s); return false; }
  boolean a15() { Object s = strs().get(0); return ints().contains(s); }
  boolean a16() { Object s = strs().iterator().next(); return ints().contains(s); }
  boolean a17() { Iterator<String> i = strs().iterator(); Object s = i.next(); return ints().contains(s); }
  boolean a18() { Iterator i = strs().iterator(); Object s = i.next(); return ints().contains(s); }
  boolean a19() { return ints().contains(strs().iterator().next()); }
  boolean a20() { Iterator i = strs().iterator(); return ints().contains(i.next()); }
  boolean a21() { for (Object k : map().keySet()) if (ints().contains(k)) return true; return false; }
  boolean a22() { for (Object k : map().values()) if (ints().contains(k)) return true; return false; }
  boolean a23() { for (Map.Entry k : map().entrySet()) if (ints().contains(k.getKey())) return true; return false; }
  boolean a24() { for (Map.Entry<String, Long> k : map().entrySet()) if (ints().contains((Object) k.getKey())) return true; return false; }
  boolean a25() { for (Map.Entry<String, Long> k : map().entrySet()) { Object v = k.getValue(); if (ints().contains(v)) return true; } return false; }
  boolean a26() { for (Object f : arr()) if (ints().contains(f)) return true; return false; }
  boolean a27(Set<String> p) { for (Object f : p) if (ints().contains(f)) return true; return false; }
  boolean a28(Iterable<String> p) { for (Object f : p) if (ints().contains(f)) return true; return false; }
  boolean a29() { for (Object f : sfld) if (ints().contains(f)) return true; return false; }
  boolean a30(String[] p) { for (Object f : p) if (ints().contains(f)) return true; return false; }
  boolean a31() { Object f = map().get("a"); return ints().contains(f); }
  boolean a32() { Object f = gen("a"); return ints().contains(f); }
  boolean a33() { List f = gen("a"); return f.contains(3); }
  boolean a34(String s) { Set k = map().keySet(); return k.contains(3); }
  boolean a35(String s) { Map k = map(); return k.containsKey(3); }
  boolean a36(String s) { Map k = map(); return k.keySet().contains(3); }
  boolean a37(String s) { Map k = map(); return k.containsValue(3); }
  boolean a38(String s) { List k = Collections.unmodifiableList(strs()); return k.contains(3); }
  boolean a39(String s) { List k = strs(); k.add(3); return k.contains(3); }
  boolean a40(String s) { List<Integer> k = (List) strs(); return k.contains(s); }
  boolean a41(String s) { List<Object> k = (List) strs(); return k.contains(3); }
  boolean a42(String s) { List<?> k = strs(); return k.contains(3); }
  boolean a43(String s) { Collection<?> k = strs(); return k.contains(3); }
  boolean a44(String s) { List<? extends Object> k = strs(); return k.contains(3); }
  boolean a45(String s) { var k = strs(); return k.contains(3); }
  boolean a46() { for (Object f : strs()) if (f.equals(3)) return true; return false; }
  boolean a47() { List l = strs(); return l.equals(3); }
  boolean a48() { List l = strs(); return new HashMap<Integer, Integer>().equals(l); }
  <T> boolean a49(List<T> p) { for (Object f : p) if (ints().contains(f)) return true; return false; }
  boolean a50(List<? extends Integer> p, String s) { for (Object f : p) if (sfld.contains(f)) return true; return false; }
  boolean a51(ListIterator<String> p) { while (p.hasNext()) { Object f = p.next(); if (ints().contains(f)) return true; } return false; }
  boolean a52(Iterator<String> p) { while (p.hasNext()) { Object f = p.next(); if (ints().contains(f)) return true; } return false; }
  boolean a53() { for (Iterator p = strs().iterator(); p.hasNext(); ) { Object f = p.next(); if (ints().contains(f)) return true; } return false; }
  boolean a54(Deque<String> p) { Object f = p.poll(); return ints().contains(f); }
  boolean a55(Enumeration<String> p) { Object f = p.nextElement(); return ints().contains(f); }
  boolean a56(Object s) { s = strs(); return ((List) s).contains(3); }
  boolean a57(List s) { s = strs(); return s.contains(3); }
  boolean a58(List s) { if (s == null) s = strs(); return s.contains(3); }
  boolean a59() { try { List l = strs(); return l.contains(3); } finally { ob = null; } }
  boolean a60() { List l = strs(); synchronized (this) { return l.contains(3); } }
}
