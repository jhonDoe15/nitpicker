package s;
import java.util.*;
import java.util.function.*;
class X0<T> { int a; public boolean equals(Object o){ return o instanceof X0 && ((X0)o).a==a; } }
class V0 { HashSet<X0<String>> f; }
class X1 { int a; public boolean equals(Object o){ return o instanceof X1 && ((X1)o).a==a; } }
class Y1 { int a; public boolean equals(Object o){ return o instanceof Y1 && ((Y1)o).a==a; } }
class V1 { void m(HashSet<X1> a, HashSet<Y1> b){ } }
class X2 { int a; public boolean equals(Object o){ return o instanceof X2 && ((X2)o).a==a; } }
class Y2 { int a; public boolean equals(Object o){ return o instanceof Y2 && ((Y2)o).a==a; } }
class V2 { HashSet<Y2> m(HashSet<X2> a){ return null; } }
class X3 { int a; public boolean equals(Object o){ return o instanceof X3 && ((X3)o).a==a; } }
class V3 { boolean m(X3 x){ Set<Object> s = new HashSet<>(); return s.add(x); } }
class X4 { int a; public boolean equals(Object o){ return o instanceof X4 && ((X4)o).a==a; } }
class V4 { Set<Object> s = new HashSet<>(); boolean m(X4 x){ return s.add(x); } }
class X5 { int a; public boolean equals(Object o){ return o instanceof X5 && ((X5)o).a==a; } }
class V5 { static Map<Object,Object> s = new TreeMap<>(); static { s.put(new X5(), null); } }
class X6 { int a; public boolean equals(Object o){ return o instanceof X6 && ((X6)o).a==a; } }
class V6 { Map<Object,Object> s = new TreeMap<>(); { s.put(new X6(), null); } V6(){} V6(int a){} }
class X7 { int a; public boolean equals(Object o){ return o instanceof X7 && ((X7)o).a==a; } }
class V7 { Object a = new HashMap<Object,Object>().get(new X7()); }
class X8 { int a; public boolean equals(Object o){ return o instanceof X8 && ((X8)o).a==a; } }
class V8 { void m(Set<Object> p, X8 x){ Runnable r = () -> p.add(x); r.run(); } }
class X9 { int a; public boolean equals(Object o){ return o instanceof X9 && ((X9)o).a==a; } }
class V9 { void m(Set<Object> p, List<X9> x){ x.forEach(p::add); } }
class X10 { int a; public boolean equals(Object o){ return o instanceof X10 && ((X10)o).a==a; } }
class V10 { void m(Set<Object> p, List<X10> x){ for (X10 y : x) p.add(y); } }
class X11 { int a; public boolean equals(Object o){ return o instanceof X11 && ((X11)o).a==a; } }
class V11 { void m(Set<Object> p, List<X11> x){ p.add(x.get(0)); } }
class X12 { int a; public boolean equals(Object o){ return o instanceof X12 && ((X12)o).a==a; } }
class V12 { void m(Set<Object> p, X12 x){
    p
      .add(
        x);
 } }
class X13 { int a; public boolean equals(Object o){ return o instanceof X13 && ((X13)o).a==a; } }
class V13 { void m(Set<Object> p, X13 x){ class L extends HashSet<X13> { } new L(); } }
class X14 { int a; public boolean equals(Object o){ return o instanceof X14 && ((X14)o).a==a; } }
class V14 { void m(Set<Object> p, X14 x){ new HashSet<X14>(){ }.add(x); } }
class X15 { int a; public boolean equals(Object o){ return o instanceof X15 && ((X15)o).a==a; } }
class V15 { HashSet<X15[]> f; }
class X16 { int a; public boolean equals(Object o){ return o instanceof X16 && ((X16)o).a==a; } }
class V16 { void m(Map<X16,X16> p){ for (X16 k : p.keySet()) p.remove(k); } }
class X17 { int a; public boolean equals(Object o){ return o instanceof X17 && ((X17)o).a==a; } }
class V17 { void m(){ Set<X17> s = Collections.newSetFromMap(new IdentityHashMap<>()); s.add(new X17()); } }
class X18 { int a; public boolean equals(Object o){ return o instanceof X18 && ((X18)o).a==a; } }
class V18 { void m(Set<X18> p, X18 x, boolean b){ Object o = b ? x : ""; p.contains(o); } }
class X19 { int a; public boolean equals(Object o){ return o instanceof X19 && ((X19)o).a==a; } }
class V19 { static class S
 extends
 HashSet<X19> {
 int q;
 S(){}
 } }
class X20 { int a; public boolean equals(Object o){ return o instanceof X20 && ((X20)o).a==a; } }
class V20 { Optional<HashSet<X20>> a(){ return null; } <Q extends HashSet<X20>> Q b(){ return null; } }
class X21 { int a; public boolean equals(Object o){ return o instanceof X21 && ((X21)o).a==a; } }
class V21 { void a() throws Exception {} Function<HashMap<X21,X21>,String> b; }
class X22 { int a; public boolean equals(Object o){ return o instanceof X22 && ((X22)o).a==a; } }
class V22 { record R(int q, HashSet<X22> t){ void later(HashSet<X22> z){} } }
class X23 { int a; public boolean equals(Object o){ return o instanceof X23 && ((X23)o).a==a; } }
class V23 { void a(HashSet<X23> z){} void b(Set<X23> q, X23 x){ q.add(x);} void a(int q, HashSet<X23> z){} static { } }
class X24 { int a; public boolean equals(Object o){ return o instanceof X24 && ((X24)o).a==a; } }
class V24 { enum E { A { boolean m(Set<Object> p){ return p.add(new X24()); } }; } }
class X25 { int a; public boolean equals(Object o){ return o instanceof X25 && ((X25)o).a==a; } }
class V25 { void m(LinkedHashMap<X25,X25> p, X25 x){ Map<X25,X25> q = p; q.put(x, x); } }
