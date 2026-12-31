package s;
import java.util.*;
class KPub { public static class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KFin { static final class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KSub { static class B { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } } static class X extends B { }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KAbs { static abstract class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KAbsEq { static abstract class X { public abstract boolean equals(Object o); }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KSelf { static class X { int a; public boolean equals(X o){ return o.a==a; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KTriv { static class X { public boolean equals(Object o){ return this == o; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KSup { static class X { public boolean equals(Object o){ return super.equals(o); } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KSubHash { static class B { public int hashCode(){ return 1; } } static class X extends B { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KAbsHash { static abstract class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } public abstract int hashCode(); }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KItf { interface X { boolean equals(Object o); }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KRec { record X(int a) { public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KFalse { static class X { public boolean equals(Object o){ return false; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
class KHasSub { static class X { int a; public boolean equals(Object o){ return o instanceof X && ((X)o).a==a; } } static class Y extends X { public int hashCode(){ return 1; } }
  void m(LinkedHashSet<X> p, X x){ p.add(x); }
  static class S extends HashSet<X> { } }
