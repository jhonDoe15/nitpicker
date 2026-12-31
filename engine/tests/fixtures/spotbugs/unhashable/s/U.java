package s;
import java.util.*;
import java.util.concurrent.*;
class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
class XS extends X { }
class OK { }
class X2 extends X { public int hashCode(){ return 1; } }
class X3 { public boolean equals(X3 o){ return true; } }
class U {
  Map<X,String> f1 = new HashMap<>();
  HashMap<X,String> f2;
  Set<X> f3;
  HashSet<X> f4;
  Map<String,X> f5;
  Hashtable<X,String> f6;
  LinkedHashMap<X,String> f7; LinkedHashSet<X> f8; ConcurrentHashMap<X,String> f9; TreeMap<X,String> f10; IdentityHashMap<X,String> f11; WeakHashMap<X,String> f12; HashSet<XS> f13; HashSet<OK> f14; HashSet<X2> f15; HashSet<X3> f16; ConcurrentMap<X,String> f17; List<HashSet<X>> f18; HashMap<X[],String> f19; HashSet<? extends X> f20; ArrayList<X> f21; HashMap<String,X> f22;
  void m1(HashMap<X,String> p){ }
  void m2(Map<X,String> p){ }
  HashSet<X> m3(){ return null; }
  Set<X> m4(){ return null; }
  void m5(Map<X,String> p, X x){ p.put(x, ""); }
  void m6(HashMap<X,String> p, X x){ p.put(x, ""); }
  void m7(HashSet<X> p, X x){ p.add(x); }
  void m8(Set<X> p, X x){ p.add(x); }
  boolean m9(HashSet<X> p, X x){ return p.contains(x); }
  Object m10(HashMap<X,String> p, X x){ return p.get(x); }
  void m11(X x){ Set<X> s = new HashSet<>(); s.add(x); System.out.println(s); }
  void m12(X x){ HashSet<X> s = new HashSet<X>(); s.add(x); System.out.println(s); }
  void m13(X x){ f1.put(x, "a"); }
  void m14(X x){ f2.put(x, "a"); }
  void m15(Object x){ f2.put((X) x, "a"); }
  void m16(X x){ HashSet<Object> s = new HashSet<>(); s.add(x); System.out.println(s); }
  void m17(X x){ HashSet s = new HashSet(); s.add(x); System.out.println(s); }
  void m18(XS x, HashSet<XS> s){ s.add(x); }
  void m19(Set<X> p, X x){ p.remove(x); }
  void m20(Map<X,X> p, X x){ p.containsKey(x); p.containsValue(x); }
  void m21(Hashtable<X,X> p, X x){ p.put(x, x); }
  void m22(ConcurrentHashMap<X,X> p, X x){ p.put(x, x); }
  void m23(TreeMap<X,X> p, X x){ p.put(x, x); }
  void m24(IdentityHashMap<X,X> p, X x){ p.put(x, x); }
  void m25(LinkedHashSet<X> p, X x){ p.add(x); }
  static class Sub extends HashSet<X> { }
  static class Sub2 extends HashMap<X,String> { }
  static class Sub3<T extends X> extends HashMap<T,String> { }
  static abstract class Sub4 implements Map<X,String> { }
}
