package s;
import java.util.*;
class KPubAbs { public static abstract class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KPubTriv { public static class X { public boolean equals(Object o){ return this == o; } }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KPubFalse { public static class X { public boolean equals(Object o){ return false; } }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KPubSelf { public static class X { int a; public boolean equals(X o){ return o.a==a; } }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KPubSup { public static class X { public boolean equals(Object o){ return super.equals(o); } }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KPubSub { public static class B { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } } public static class X extends B { }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KSubAbs { public static abstract class B { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } } public static class X extends B { }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KPubItf { public static class X implements J { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } } interface J { int hashCode(); }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KLow { static class X { int a; public boolean equals(Object o){ if (o == null) return false; return o instanceof X && ((X)o).a==a; } public String toString(){ return ""; } }
  void m(LinkedHashSet<Object> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
