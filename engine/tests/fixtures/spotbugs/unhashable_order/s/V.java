package s;
import java.util.*;
import java.util.concurrent.*;
class X0 { int a; public boolean equals(Object o){ return o instanceof X0 && ((X0)o).a==a; } }
class V0 { void m(HashSet<X0> p, X0 x){ p.add(x); } }
class X1 { int a; public boolean equals(Object o){ return o instanceof X1 && ((X1)o).a==a; } }
class V1 { void m(Set<X1> p, X1 x){ p.add(x); } }
class X2 { int a; public boolean equals(Object o){ return o instanceof X2 && ((X2)o).a==a; } }
class V2 { void m(HashMap<X2,String> p, X2 x){ p.put(x, ""); } }
class X3 { int a; public boolean equals(Object o){ return o instanceof X3 && ((X3)o).a==a; } }
class V3 { void m(Map<X3,String> p, X3 x){ p.put(x, ""); } }
class X4 { int a; public boolean equals(Object o){ return o instanceof X4 && ((X4)o).a==a; } }
class V4 { boolean m(HashSet<X4> p, X4 x){ return p.contains(x); } }
class X5 { int a; public boolean equals(Object o){ return o instanceof X5 && ((X5)o).a==a; } }
class V5 { Object m(HashMap<X5,String> p, X5 x){ return p.get(x); } }
class X6 { int a; public boolean equals(Object o){ return o instanceof X6 && ((X6)o).a==a; } }
class V6 { Object m(Map<X6,String> p, X6 x){ return p.get(x); } }
class X7 { int a; public boolean equals(Object o){ return o instanceof X7 && ((X7)o).a==a; } }
class V7 { void m(X7 x){ Set<X7> s = new HashSet<>(); s.add(x); System.out.println(s); } }
class X8 { int a; public boolean equals(Object o){ return o instanceof X8 && ((X8)o).a==a; } }
class V8 { void m(X8 x){ HashSet<X8> s = new HashSet<X8>(); s.add(x); System.out.println(s); } }
class X9 { int a; public boolean equals(Object o){ return o instanceof X9 && ((X9)o).a==a; } }
class V9 { void m(X9 x){ HashSet<Object> s = new HashSet<>(); s.add(x); System.out.println(s); } }
class X10 { int a; public boolean equals(Object o){ return o instanceof X10 && ((X10)o).a==a; } }
class V10 { void m(X10 x){ HashSet s = new HashSet(); s.add(x); System.out.println(s); } }
class X11 { int a; public boolean equals(Object o){ return o instanceof X11 && ((X11)o).a==a; } }
class V11 { void m(Hashtable<X11,X11> p, X11 x){ p.put(x, x); } }
class X12 { int a; public boolean equals(Object o){ return o instanceof X12 && ((X12)o).a==a; } }
class V12 { void m(ConcurrentHashMap<X12,X12> p, X12 x){ p.put(x, x); } }
class X13 { int a; public boolean equals(Object o){ return o instanceof X13 && ((X13)o).a==a; } }
class V13 { void m(TreeMap<X13,X13> p, X13 x){ p.put(x, x); } }
class X14 { int a; public boolean equals(Object o){ return o instanceof X14 && ((X14)o).a==a; } }
class V14 { void m(IdentityHashMap<X14,X14> p, X14 x){ p.put(x, x); } }
class X15 { int a; public boolean equals(Object o){ return o instanceof X15 && ((X15)o).a==a; } }
class V15 { void m(LinkedHashSet<X15> p, X15 x){ p.add(x); } }
class X16 { int a; public boolean equals(Object o){ return o instanceof X16 && ((X16)o).a==a; } }
class V16 { void m(LinkedHashMap<X16,X16> p, X16 x){ p.put(x,x); } }
class X17 { int a; public boolean equals(Object o){ return o instanceof X17 && ((X17)o).a==a; } }
class V17 { void m(WeakHashMap<X17,X17> p, X17 x){ p.put(x,x); } }
class X18 { int a; public boolean equals(Object o){ return o instanceof X18 && ((X18)o).a==a; } }
class V18 { void m(ConcurrentMap<X18,X18> p, X18 x){ p.put(x,x); } }
class X19 { int a; public boolean equals(Object o){ return o instanceof X19 && ((X19)o).a==a; } }
class V19 { HashMap<X19,String> f; }
class X20 { int a; public boolean equals(Object o){ return o instanceof X20 && ((X20)o).a==a; } }
class V20 { Map<X20,String> f; }
class X21 { int a; public boolean equals(Object o){ return o instanceof X21 && ((X21)o).a==a; } }
class V21 { HashSet<X21> f; }
class X22 { int a; public boolean equals(Object o){ return o instanceof X22 && ((X22)o).a==a; } }
class V22 { Set<X22> f; }
class X23 { int a; public boolean equals(Object o){ return o instanceof X23 && ((X23)o).a==a; } }
class V23 { Set<X23> f = new HashSet<>(); }
class X24 { int a; public boolean equals(Object o){ return o instanceof X24 && ((X24)o).a==a; } }
class V24 { Set<X24> f = new HashSet<X24>(); }
class X25 { int a; public boolean equals(Object o){ return o instanceof X25 && ((X25)o).a==a; } }
class V25 { HashSet<X25> m(){ return null; } }
class X26 { int a; public boolean equals(Object o){ return o instanceof X26 && ((X26)o).a==a; } }
class V26 { Set<X26> m(){ return null; } }
class X27 { int a; public boolean equals(Object o){ return o instanceof X27 && ((X27)o).a==a; } }
class V27 { void m(HashSet<X27> x){ } }
class X28 { int a; public boolean equals(Object o){ return o instanceof X28 && ((X28)o).a==a; } }
class V28 { void m(HashMap<X28,X28> x){ } }
class X29 { int a; public boolean equals(Object o){ return o instanceof X29 && ((X29)o).a==a; } }
class V29 { void m(HashMap<String,X29> x){ } }
class X30 { int a; public boolean equals(Object o){ return o instanceof X30 && ((X30)o).a==a; } }
class V30 { List<HashSet<X30>> f; }
class X31 { int a; public boolean equals(Object o){ return o instanceof X31 && ((X31)o).a==a; } }
class V31 { HashMap<X31[],X31> f; }
class X32 { int a; public boolean equals(Object o){ return o instanceof X32 && ((X32)o).a==a; } }
class V32 { HashSet<? extends X32> f; }
class X33 { int a; public boolean equals(Object o){ return o instanceof X33 && ((X33)o).a==a; } }
class V33 { Hashtable<X33,X33> f; }
class X34 { int a; public boolean equals(Object o){ return o instanceof X34 && ((X34)o).a==a; } }
class V34 { ConcurrentHashMap<X34,X34> f; }
class X35 { int a; public boolean equals(Object o){ return o instanceof X35 && ((X35)o).a==a; } }
class V35 { LinkedHashSet<X35> f; }
class X36 { int a; public boolean equals(Object o){ return o instanceof X36 && ((X36)o).a==a; } }
class V36 { WeakHashMap<X36,X36> f; }
class X37 { int a; public boolean equals(Object o){ return o instanceof X37 && ((X37)o).a==a; } }
class V37 { static class S extends HashSet<X37> { } }
class X38 { int a; public boolean equals(Object o){ return o instanceof X38 && ((X38)o).a==a; } }
class V38 { static class S extends HashMap<X38,X38> { } }
class X39 { int a; public boolean equals(Object o){ return o instanceof X39 && ((X39)o).a==a; } }
class V39 { static class S<T extends X39> extends HashSet<T> { } }
class X40 { int a; public boolean equals(Object o){ return o instanceof X40 && ((X40)o).a==a; } }
class V40 { static abstract class S implements Set<X40> { } }
class X41 { int a; public boolean equals(Object o){ return o instanceof X41 && ((X41)o).a==a; } }
class V41 { static abstract class S implements Map<X41,X41> { } }
class X42 { int a; public boolean equals(Object o){ return o instanceof X42 && ((X42)o).a==a; } }
class V42 { static class S extends LinkedHashMap<X42,String> { } }
class X43 { int a; public boolean equals(Object o){ return o instanceof X43 && ((X43)o).a==a; } }
class V43 { static class S extends Hashtable<X43,String> { } }
class X44 { int a; public boolean equals(Object o){ return o instanceof X44 && ((X44)o).a==a; } }
class V44 { boolean m(HashMap<X44,X44> p, X44 x){ return p.containsKey(x); } }
class X45 { int a; public boolean equals(Object o){ return o instanceof X45 && ((X45)o).a==a; } }
class V45 { Object m(HashMap<X45,X45> p, X45 x){ return p.remove(x); } }
class X46 { int a; public boolean equals(Object o){ return o instanceof X46 && ((X46)o).a==a; } }
class V46 { boolean m(HashSet<X46> p, X46 x){ return p.remove(x); } }
class X47 { int a; public boolean equals(Object o){ return o instanceof X47 && ((X47)o).a==a; } }
class V47 { void m(HashMap<X47,X47> p, X47 x){ p.putIfAbsent(x,x); } }
class X48 { int a; public boolean equals(Object o){ return o instanceof X48 && ((X48)o).a==a; } }
class V48 { void m(HashMap<String,X48> p, X48 x){ p.put("",x); } }
class X49 { int a; public boolean equals(Object o){ return o instanceof X49 && ((X49)o).a==a; } }
class V49 { boolean m(HashMap<String,X49> p, X49 x){ return p.containsValue(x); } }
class X50 { int a; public boolean equals(Object o){ return o instanceof X50 && ((X50)o).a==a; } }
class V50 { Object m(Map<X50,X50> p, X50 x){ Map<X50,X50> q = new HashMap<>(); q.put(x,x); return q; } }
class X51 { int a; public boolean equals(Object o){ return o instanceof X51 && ((X51)o).a==a; } }
class V51 { Object m(X51 x){ Map<X51,X51> q = new HashMap<X51,X51>(); q.put(x,x); return q; } }
class X52 { int a; public boolean equals(Object o){ return o instanceof X52 && ((X52)o).a==a; } }
class V52 { static final Set<X52> F = new HashSet<>(); void m(X52 x){ F.add(x); } }
class X53 { int a; public boolean equals(Object o){ return o instanceof X53 && ((X53)o).a==a; } }
class V53 { private final Set<X53> f = new HashSet<>(); void m(X53 x){ f.add(x); } }
class X54 { int a; public boolean equals(Object o){ return o instanceof X54 && ((X54)o).a==a; } }
class V54 { private final HashSet<X54> f = new HashSet<>(); void m(X54 x){ f.add(x); } }
class X55 { int a; public boolean equals(Object o){ return o instanceof X55 && ((X55)o).a==a; } }
class V55 { private final Map<X55,String> f = new HashMap<>(); void m(X55 x){ f.put(x,""); } }
class X56 { int a; public boolean equals(Object o){ return o instanceof X56 && ((X56)o).a==a; } }
class V56 { int m(X56 x){ return x.hashCode(); } }
class X57 { int a; public boolean equals(Object o){ return o instanceof X57 && ((X57)o).a==a; } }
class V57 { int m(X57 x){ return Objects.hash(x); } }
class X58 { int a; public boolean equals(Object o){ return o instanceof X58 && ((X58)o).a==a; } }
class V58 { int m(X58 x){ return Objects.hashCode(x); } }
class X59 { int a; public boolean equals(Object o){ return o instanceof X59 && ((X59)o).a==a; } }
class V59 { Object m(X59 x){ return Set.of(x); } }
class X60 { int a; public boolean equals(Object o){ return o instanceof X60 && ((X60)o).a==a; } }
class V60 { Object m(List<X60> x){ return x.stream().collect(java.util.stream.Collectors.toSet()); } }
class X61 { int a; public boolean equals(Object o){ return o instanceof X61 && ((X61)o).a==a; } }
class V61 { Object m(List<X61> x){ return new HashSet<X61>(x); } }
class X62 { int a; public boolean equals(Object o){ return o instanceof X62 && ((X62)o).a==a; } }
class V62 { Object m(List<X62> x){ HashSet<X62> s = new HashSet<X62>(x); return s; } }
class X63 { int a; public boolean equals(Object o){ return o instanceof X63 && ((X63)o).a==a; } }
class V63 { int m(Hashtable<X63,X63> p, X63 x){ p.get(x); return 1; } }
class X64 { int a; public boolean equals(Object o){ return o instanceof X64 && ((X64)o).a==a; } }
class V64 { <T extends X64> void m(HashSet<T> p, T x){ p.add(x); } }
