package s;
import java.util.*;
import java.util.concurrent.*;
class X0 { int a; public boolean equals(Object o){ return o instanceof X0 && ((X0)o).a==a; } }
class V0 { boolean m(Map<X0,X0> p, X0 x){ return p.containsKey(x); } }
class X1 { int a; public boolean equals(Object o){ return o instanceof X1 && ((X1)o).a==a; } }
class V1 { Object m(Map<X1,X1> p, X1 x){ return p.remove(x); } }
class X2 { int a; public boolean equals(Object o){ return o instanceof X2 && ((X2)o).a==a; } }
class V2 { boolean m(Set<X2> p, X2 x){ return p.remove(x); } }
class X3 { int a; public boolean equals(Object o){ return o instanceof X3 && ((X3)o).a==a; } }
class V3 { boolean m(Set<X3> p, X3 x){ return p.contains(x); } }
class X4 { int a; public boolean equals(Object o){ return o instanceof X4 && ((X4)o).a==a; } }
class V4 { boolean m(ConcurrentHashMap<X4,X4> p, X4 x){ return p.containsKey(x); } }
class X5 { int a; public boolean equals(Object o){ return o instanceof X5 && ((X5)o).a==a; } }
class V5 { Object m(ConcurrentHashMap<X5,X5> p, X5 x){ return p.get(x); } }
class X6 { int a; public boolean equals(Object o){ return o instanceof X6 && ((X6)o).a==a; } }
class V6 { Object m(Hashtable<X6,X6> p, X6 x){ return p.remove(x); } }
class X7 { int a; public boolean equals(Object o){ return o instanceof X7 && ((X7)o).a==a; } }
class V7 { static class MS extends HashSet<Object> { } boolean m(MS p, X7 x){ return p.add(x); } }
class X8 { int a; public boolean equals(Object o){ return o instanceof X8 && ((X8)o).a==a; } }
class V8 { static class MS extends HashMap<Object,X8> { } Object m(MS p, X8 x){ return p.put(x,x); } }
class X9 { int a; public boolean equals(Object o){ return o instanceof X9 && ((X9)o).a==a; } }
class V9 { static class MS extends HashSet<Object> { boolean m(X9 x){ return add(x); } } }
class X10 { int a; public boolean equals(Object o){ return o instanceof X10 && ((X10)o).a==a; } }
class V10 { static class MS extends HashSet<Object> { boolean m(X10 x){ return super.add(x); } } }
class X11 { int a; public boolean equals(Object o){ return o instanceof X11 && ((X11)o).a==a; } }
class V11 { Object m(Map<X11,X11> p, X11 x){ return p.getOrDefault(x,x); } }
class X12 { int a; public boolean equals(Object o){ return o instanceof X12 && ((X12)o).a==a; } }
class V12 { Object m(Map<Object,X12> p, Object x){ return p.get((X12) x); } }
class X13 { int a; public boolean equals(Object o){ return o instanceof X13 && ((X13)o).a==a; } }
class V13 { Object m(Map<Object,X13> p){ return p.get(new X13()); } }
class X14 { int a; public boolean equals(Object o){ return o instanceof X14 && ((X14)o).a==a; } }
class V14 { Object m(Map<Object,X14> p){ Object o = new X14(); return p.get(o); } }
class X15 { int a; public boolean equals(Object o){ return o instanceof X15 && ((X15)o).a==a; } }
class V15 { Object m(Map<Object,X15> p, X15[] x){ return p.get(x); } }
class X16 { int a; public boolean equals(Object o){ return o instanceof X16 && ((X16)o).a==a; } }
class V16 { boolean m(Collection<X16> p, X16 x){ return p.add(x); } }
class X17 { int a; public boolean equals(Object o){ return o instanceof X17 && ((X17)o).a==a; } }
class V17 { boolean m(SortedSet<X17> p, X17 x){ return p.add(x); } }
class X18 { int a; public boolean equals(Object o){ return o instanceof X18 && ((X18)o).a==a; } }
class V18 { boolean m(TreeSet<X18> p, X18 x){ return p.add(x); } }
class X19 { int a; public boolean equals(Object o){ return o instanceof X19 && ((X19)o).a==a; } }
class V19 { boolean m(Properties p, X19 x){ return p.contains(x); } }
class X20 { int a; public boolean equals(Object o){ return o instanceof X20 && ((X20)o).a==a; } }
class V20 { boolean m(LinkedHashMap<X20,X20> p, X20 x){ return p.remove(x, x); } }
class X21 { int a; public boolean equals(Object o){ return o instanceof X21 && ((X21)o).a==a; } }
class V21 { Object m(HashMap<Object,X21> p, X21 x){ return p.merge(x,x,null) ; } }
class X22 { int a; public boolean equals(Object o){ return o instanceof X22 && ((X22)o).a==a; } }
class V22 { private final Set<X22> f = Collections.newSetFromMap(new IdentityHashMap<>()); void m(X22 x){ f.add(x); } }
class X23 { int a; public boolean equals(Object o){ return o instanceof X23 && ((X23)o).a==a; } }
class V23 { Object m(EnumMap<TimeUnit,X23> p, X23 x){ return p.get(x); } }
class X24 { int a; public boolean equals(Object o){ return o instanceof X24 && ((X24)o).a==a; } }
class V24 { Object m(X24 x){ return new HashMap<X24,X24>().get(x); } }
class X25 { int a; public boolean equals(Object o){ return o instanceof X25 && ((X25)o).a==a; } }
class V25 { void m(ConcurrentSkipListMap<X25,X25> p, X25 x){ p.put(x,x); } }
class X26 { int a; public boolean equals(Object o){ return o instanceof X26 && ((X26)o).a==a; } }
class V26 { void m(AbstractMap<X26,X26> p, X26 x){ p.put(x,x); } }
class X27 { int a; public boolean equals(Object o){ return o instanceof X27 && ((X27)o).a==a; } }
class V27 { void m(AbstractSet<X27> p, X27 x){ p.add(x); } }
class X28 { int a; public boolean equals(Object o){ return o instanceof X28 && ((X28)o).a==a; } }
class V28 { IdentityHashMap<X28,X28> f; }
class X29 { int a; public boolean equals(Object o){ return o instanceof X29 && ((X29)o).a==a; } }
class V29 { ConcurrentMap<X29,X29> f; }
class X30 { int a; public boolean equals(Object o){ return o instanceof X30 && ((X30)o).a==a; } }
class V30 { class In<T> { HashSet<X30> z; } }
class X31 { int a; public boolean equals(Object o){ return o instanceof X31 && ((X31)o).a==a; } }
class V31 { void m(){ HashSet<X31> z = null; } }
class X32 { int a; public boolean equals(Object o){ return o instanceof X32 && ((X32)o).a==a; } }
class V32 { void m(){ HashSet<X32> z = new HashSet<>(); System.out.println(z); } }
class X33 { int a; public boolean equals(Object o){ return o instanceof X33 && ((X33)o).a==a; } }
class V33 { <T extends HashSet<X33>> void m(T t){ } }
class X34 { int a; public boolean equals(Object o){ return o instanceof X34 && ((X34)o).a==a; } }
class V34 { void m(HashSet<X34>[] t){ } }
class X35 { int a; public boolean equals(Object o){ return o instanceof X35 && ((X35)o).a==a; } }
class V35 { void m(HashSet<X35>... t){ } }
class X36 { int a; public boolean equals(Object o){ return o instanceof X36 && ((X36)o).a==a; } }
class V36 { void m(MyM<X36> t){ } static class MyM<T> extends HashMap<T,T> { } }
class X37 { int a; public boolean equals(Object o){ return o instanceof X37 && ((X37)o).a==a; } }
class V37 { record R(HashSet<X37> t){ } }
class X38 { int a; public boolean equals(Object o){ return o instanceof X38 && ((X38)o).a==a; } }
class V38 { interface R { HashSet<X38> t(); } }
class X39 { int a; public boolean equals(Object o){ return o instanceof X39 && ((X39)o).a==a; } }
class V39 { abstract static class R { abstract HashSet<X39> t(); } }
class X40 { int a; public boolean equals(Object o){ return o instanceof X40 && ((X40)o).a==a; } }
class V40 { Map<String,HashMap<X40,X40>> f; }
class X41 { int a; public boolean equals(Object o){ return o instanceof X41 && ((X41)o).a==a; } }
class V41 { HashMap<HashMap<String,X41>,X41> f; }
class X42 { int a; public boolean equals(Object o){ return o instanceof X42 && ((X42)o).a==a; } }
class V42 { HashMap<HashSet<X42>,String> f; }
class X43 { int a; public boolean equals(Object o){ return o instanceof X43 && ((X43)o).a==a; } }
class V43 { static class S extends ArrayList<HashSet<X43>> { } }
class X44 { int a; public boolean equals(Object o){ return o instanceof X44 && ((X44)o).a==a; } }
class V44 { interface S extends Supp<HashSet<X44>> { } interface Supp<T> { } }
class X45 { int a; public boolean equals(Object o){ return o instanceof X45 && ((X45)o).a==a; } }
class V45 { static class S<T> extends HashSet<X45> { HashSet<T> z; } }
class X46 { int a; public boolean equals(Object o){ return o instanceof X46 && ((X46)o).a==a; } }
class V46 { private HashSet<X46> f; void z(){ f = null; } }
class X47 { int a; public boolean equals(Object o){ return o instanceof X47 && ((X47)o).a==a; } }
class V47 { void m() { Runnable r = () -> { HashSet<X47> z = null; }; } }
class X48 { int a; public boolean equals(Object o){ return o instanceof X48 && ((X48)o).a==a; } }
class V48 { V48(HashSet<X48> z){ } }
class X49 { int a; public boolean equals(Object o){ return o instanceof X49 && ((X49)o).a==a; } }
class V49 { ConcurrentHashMap<X49,X49> m(){ return null; } }
class X50 { int a; public boolean equals(Object o){ return o instanceof X50 && ((X50)o).a==a; } }
class V50 { HashSet<X50> f; HashSet<X50> g; }
class X51 { int a; public boolean equals(Object o){ return o instanceof X51 && ((X51)o).a==a; } }
class V51 { HashSet<X51> a(){ return null; } HashSet<X51> f; HashSet<X51> b(){ return null; } }
class X52 { int a; public boolean equals(Object o){ return o instanceof X52 && ((X52)o).a==a; } }
class V52 { static class S extends HashSet<X52> { HashSet<X52> f; } }
class X53 { int a; public boolean equals(Object o){ return o instanceof X53 && ((X53)o).a==a; } }
class V53 { void a(HashSet<Object> p, X53 x){ p.add(x); p.contains(x); } void b(HashSet<Object> p, X53 x){ p.add(x); } }
