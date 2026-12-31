package s;
import java.util.*;
import java.util.concurrent.*;
class C {
  static List<Integer> ints() { return new ArrayList<>(); }
  static List<String> strs() { return new ArrayList<>(); }
  static List<List<String>> lls() { return new ArrayList<>(); }
  static Map<String, Long> map() { return new HashMap<>(); }
  static HashMap<String, Long> hmap() { return new HashMap<>(); }
  static ConcurrentHashMap<String, Long> cmap() { return new ConcurrentHashMap<>(); }
  static Iterator<String> it() { return null; }
  static <T> List<T> gen(T t) { return null; }
  static List<? extends String> ext() { return null; }
  static List<? super String> sup() { return null; }
  static List<?> wild() { return null; }
  List<Integer> fld; List<String> sfld; Map<String, Long> mfld; boolean t; Iterator<String> itf;
  boolean b01() { Map<String, Long> m = map(); Object f = m.get("a"); return ints().contains(f); }
  boolean b02() { Map m = map(); Object f = m.get("a"); return ints().contains(f); }
  boolean b03(Map<String, Long> m) { Object f = m.get("a"); return ints().contains(f); }
  boolean b04() { Object f = mfld.get("a"); return ints().contains(f); }
  boolean b05() { Object f = hmap().get("a"); return ints().contains(f); }
  boolean b06() { Object f = cmap().get("a"); return ints().contains(f); }
  boolean b07() { return ints().contains(map().get("a")); }
  boolean b08() { return ints().contains(map().getOrDefault("a", 1L)); }
  boolean b09() { return ints().contains(map().remove("a")); }
  boolean b10() { return ints().contains(map().put("a", 1L)); }
  boolean b11() { return ints().contains(strs().get(0)); }
  boolean b12() { return ints().contains(it().next()); }
  boolean b13() { return ints().contains(itf.next()); }
  boolean b14() { Object o = it().next(); return ints().contains(o); }
  boolean b15() { Object o = itf.next(); return ints().contains(o); }
  boolean b16() { for (Iterator<String> i = strs().iterator(); i.hasNext(); ) if (ints().contains(i.next())) return true; return false; }
  boolean b17() { for (Iterator<String> i = strs().iterator(); i.hasNext(); ) { Object o = i.next(); if (ints().contains(o)) return true; } return false; }
  boolean b18() { for (Object f : ext()) if (ints().contains(f)) return true; return false; }
  boolean b19() { for (Object f : sup()) if (ints().contains(f)) return true; return false; }
  boolean b20() { for (Object f : wild()) if (ints().contains(f)) return true; return false; }
  boolean b21() { List l = ext(); return l.contains(3); }
  boolean b22() { List l = sup(); return l.contains(3); }
  boolean b23() { List l = wild(); return l.contains(3); }
  boolean b24() { List<String> l = ext2(); return l.contains(3); }
  static List<String> ext2() { return null; }
  boolean b25() { for (Object f : lls()) if (ints().contains(f)) return true; return false; }
  boolean b26() { for (List f : lls()) if (f.contains(3)) return true; return false; }
  boolean b27() { for (Object f : lls()) if (((List) f).contains(3)) return true; return false; }
  boolean b28() { Collection c = lls().iterator().next(); return c.contains(3); }
  boolean b29() { Object c = strs(); return ints().contains(c); }
  boolean b30() { List l = strs(); List m = (List) l; return m.contains(3); }
  boolean b31() { List l = strs(); Collection m = (Collection) l; return m.contains(3); }
  boolean b32() { Collection l = strs(); List m = (List) l; return m.contains(3); }
  boolean b33() { List l = (List) (Object) strs(); return l.contains(3); }
  boolean b34() { List<Integer> l = (List<Integer>) (List) strs(); return l.contains(3); }
  boolean b35() { List<Integer> l = (List<Integer>) (List<?>) strs(); return l.contains("a"); }
  boolean b36() { List<Integer> l = (List) strs(); l = ints(); return l.contains(3L); }
  boolean b37() { List l = strs(); if (t) l = null; return l.contains(3); }
  boolean b38() { List l = null; try { l = strs(); } finally { t = true; } return l.contains(3); }
  boolean b39() { List l = strs(); for (int i = 0; i < 3; i++) { if (l.contains(3)) return true; l = ints(); } return false; }
  boolean b40() { List l; switch (hashCode()) { case 1: l = strs(); break; default: l = sfld; } return l.contains(3); }
  boolean b41() { List l; return (l = strs()).contains(3); }
  boolean b42() { List l; if ((l = strs()) != null) return l.contains(3); return false; }
  boolean b43() { List l, m; l = m = strs(); return l.contains(3) || m.contains(4); }
  boolean b44() { List l = strs(); Set s = new HashSet(); return s.containsAll(l) || ints().containsAll(l); }
  boolean b45() { List l = strs(); return l.containsAll(ints()); }
  boolean b46() { List l = strs(); return ints().removeAll(l); }
  boolean b47() { List l = strs(); return Objects.equals(l, 3); }
  boolean b48() { Object o = strs().iterator(); return ints().contains(o); }
  boolean b49() { Iterator i = strs().iterator(); return ints().contains(i); }
  boolean b50() { Iterator i = strs().iterator(); return i.equals(3); }
  boolean b51() { for (Object k : hmap().keySet()) if (ints().contains(k)) return true; return false; }
  boolean b54() { for (Object k : map().entrySet()) if (ints().contains(k)) return true; return false; }
  boolean b55() { Object k = map().entrySet().iterator().next(); return ints().contains(k); }
  boolean b56() { Set k = map().entrySet(); return k.contains(3); }
  boolean b57() { Object f = new ArrayList<String>().iterator().next(); return ints().contains(f); }
  boolean b58() { List<String> x = new ArrayList<>(); Object f = x.iterator().next(); return ints().contains(f); }
  boolean b59() { ListIterator i = strs().listIterator(); Object f = i.next(); return ints().contains(f); }
  boolean b60(String[][] p) { for (Object[] q : p) for (Object f : q) if (ints().contains(f)) return true; return false; }
  boolean b61(String[] p) { Object f = p[0]; return ints().contains(f); }
  boolean b62(String[] p) { Object[] q = p; Object f = q[0]; return ints().contains(f); }
  boolean b63() { List l = Arrays.asList("a"); return l.contains(3); }
  boolean b64() { List l = t ? strs() : null; return l.contains(3); }
  boolean b65() { return ((List) strs()).contains(3); }
  boolean b66() { return ((Collection) strs()).contains(3); }
  boolean b67() { return ((List<Integer>) (List) strs()).contains("a"); }
  boolean b68() { return ((ArrayList) strs()).contains(3); }
  boolean b69() { ArrayList l = (ArrayList) strs(); return l.contains(3); }
  boolean b70() { ArrayList<String> l = (ArrayList<String>) strs(); return l.contains(3); }
}
