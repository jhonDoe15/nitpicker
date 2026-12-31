package s;
class B0 { int a; public boolean equals(Object o){ return o instanceof B0 && ((B0) o).a == a; } public int hashCode(){ return 1; } } class B0a extends B0 { } class B0b extends B0 { }
class B1 { int a; public boolean equals(Object o){ return this == o || o != null && o.hashCode() == 4; } public int hashCode(){ return 1; } } class B1a extends B1 { } class B1b extends B1 { }
class B2 { int a; public boolean equals(Object o){ return o != null && getClass() == o.getClass() && ((B2) o).a == a; } public int hashCode(){ return 1; } } class B2a extends B2 { } class B2b extends B2 { }
class B3 { int a; public boolean equals(Object o){ return o != null && getClass() == o.getClass() && a == 3; } public int hashCode(){ return 1; } } class B3a extends B3 { } class B3b extends B3 { }
class B4 { int a; public boolean equals(Object o){ return o instanceof B4 && ((B4) o).a == a; } public int hashCode(){ return 1; } } class B4a extends B4 { public boolean equals(Object o){ return super.equals(o); } public int hashCode(){ return 1; } } class B4b extends B4 { }
abstract class B5 { public abstract boolean equals(Object o); public int hashCode(){ return 1; } } class B5a extends B5 { public boolean equals(Object o){ return o == this; } } class B5b extends B5 { public boolean equals(Object o){ return o == this; } }
class E {
  boolean a0(B0a a, B0b b){ return a.equals(b); }
  boolean a1(B1a a, B1b b){ return a.equals(b); }
  boolean a2(B2a a, B2b b){ return a.equals(b); }
  boolean a3(B3a a, B3b b){ return a.equals(b); }
  boolean a4(B4a a, B4b b){ return a.equals(b); }
  boolean a4b(B4b a, B4a b){ return a.equals(b); }
  boolean a5(B5a a, B5b b){ return a.equals(b); }
  boolean a6(B0a a, B1 b){ return a.equals(b); }
  boolean a7(java.util.Date a, java.sql.Date b, java.sql.Time c){ return b.equals(c); }
  boolean a8(java.math.BigDecimal a, java.math.BigInteger b){ return a.equals(b); }
  boolean a9(IllegalStateException a, NullPointerException b){ return a.equals(b); }
  boolean a10(java.util.LinkedHashSet<B0> a, java.util.TreeSet<B0> b){ return a.equals(b); }
  boolean a11(java.util.ArrayDeque<B0> a, java.util.PriorityQueue<B0> b){ return a.equals(b); }
  boolean a12(java.util.HashMap<B0,B0> a, java.util.Properties b){ return a.equals(b); }
}
