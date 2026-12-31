package s;
import java.util.*;
class X0 { int a; public boolean equals(Object o){ return o instanceof X0 && ((X0)o).a==a; } }
class V0 { static class S extends HashSet<X0> { void m(HashSet<X0> b){} } }
class X1 { int a; public boolean equals(Object o){ return o instanceof X1 && ((X1)o).a==a; } }
class V1 { void m(X1 x){ Set<X1> s = new HashSet<>() { int q; }; s.add(x); } }
class X2 { int a; public boolean equals(Object o){ return o instanceof X2 && ((X2)o).a==a; } }
class V2 { void m(HashSet<String> a, HashSet<X2> b){} }
class X3 { int a; public boolean equals(Object o){ return o instanceof X3 && ((X3)o).a==a; } }
class V3 { <T extends X3> void m(Map<T,T> p, T x){ p.put(x, x); } }
class X4 { int a; public boolean equals(Object o){ return o instanceof X4 && ((X4)o).a==a; } }
class V4<T extends X4> { void m(Map<T,T> p, T x){ p.put(x, x); } }
class X5 { int a; public boolean equals(Object o){ return o instanceof X5 && ((X5)o).a==a; } }
class V5 { void m(Map<X5,Integer> p){ for (Map.Entry<X5,Integer> e : p.entrySet()) p.remove(e.getKey()); } }
class X6 { int a; public boolean equals(Object o){ return o instanceof X6 && ((X6)o).a==a; } }
class V6 { void m(Map<X6,Integer> p, X6[] q){ p.remove(q[0]); for (X6 z : q) p.get(z); } }
class X7 { int a; public boolean equals(Object o){ return o instanceof X7 && ((X7)o).a==a; } X7 self(){ return this; } }
class V7 { void m(Map<X7,Integer> p, X7 q){ p.remove(q.self()); } }
class X8 { int a; public boolean equals(Object o){ return o instanceof X8 && ((X8)o).a==a; } void reg(Set<X8> s){ s.add(this); } }
class X9 { int a; public boolean equals(Object o){ return o instanceof X9 && ((X9)o).a==a; } }
class V9 { X9 f; X9[] g; void m(Map<X9,Integer> p){ p.remove(f); } }
class X10 { int a; public boolean equals(Object o){ return o instanceof X10 && ((X10)o).a==a; } static final X10 A = new X10(){ }; }
class V10 { void m(Map<X10,Integer> p){ p.remove(X10.A); } }
class X11 { int a; public boolean equals(Object o){ return o instanceof X11 && ((X11)o).a==a; } }
class V11 { Object g; V11(){ g = new X11(); } void m(Map<Object,Integer> p){ p.remove(g); } }
class X12 { int a; public boolean equals(Object o){ return o instanceof X12 && ((X12)o).a==a; } }
class V12 { <K> void m(HashMap<K, X12> p, Iterator<X12> it){ while (it.hasNext()) p.get(it.next()); } }
class X13 { int a; public boolean equals(Object o){ return o instanceof X13 && ((X13)o).a==a; } }
class V13 { Set<X13> s; Set<X13> get(){ return s; } void m(X13 x){ get().add(x); if (x == null) return; } }
class X14 { int a; public boolean equals(Object o){ return o instanceof X14 && ((X14)o).a==a; } }
class V14 { HashSet<Object> q; void m(Object x){ if (x instanceof X14) q.add(x); } }
class X15 { int a; public boolean equals(Object o){ return o instanceof X15 && ((X15)o).a==a; } }
class V15 { HashSet<Object> q; void m(Object x){ if (x instanceof X15 z) q.add(z); } }
