package tests;
import java.util.*;
class B0 { int a; public boolean equals(Object o) { return o instanceof B0 && ((B0) o).a == a; } public int hashCode() { return a; } }
class D01 extends B0 { int b; public boolean equals(Object o) { return o instanceof D01 && ((D01) o).b == b; } } // inst
class D02 extends B0 { int b; public boolean equals(Object o) { return super.equals(o) && o instanceof D02 && ((D02) o).b == b; } } // super-first
class D03 extends B0 { int b; public boolean equals(Object o) { return o instanceof D03 && super.equals(o); } } // super-last
class D04 extends B0 { int b; public boolean equals(Object o) { if (this == o) return true; if (!(o instanceof D04)) return false; return ((D04) o).b == b; } } // this-first
class D05 extends B0 { int b; public boolean equals(Object o) { if (o == null || getClass() != o.getClass()) return false; return ((D05) o).b == b; } } // getclass
class D06 extends B0 { int b; public boolean equals(Object o) { return o instanceof B0; } } // inst-super
class D07 extends B0 { int b; public boolean equals(Object o) { return o instanceof D07; } } // only-inst
class D08 extends B0 { int b; public boolean equals(Object o) { return o == this; } } // identity
class D09 extends B0 { public boolean equals(Object o) { return super.equals(o); } } // only-super
class B1 { int a; public boolean equals(Object o) { return o != null && o.getClass() == getClass() && ((B1) o).a == a; } public int hashCode() { return a; } }
class D11 extends B1 { int b; public boolean equals(Object o) { return o instanceof D11 && ((D11) o).b == b; } } // inst-of-getclass
class B2 { int a; public final int hashCode() { return a; } public boolean equals(Object o) { return this == o; } }
class D21 extends B2 { int b; public boolean equals(Object o) { return o instanceof D21 && ((D21) o).b == b; } } // inst-of-identity
abstract class B3 { int a; public boolean equals(Object o) { return o instanceof B3 && ((B3) o).a == a; } public int hashCode() { return a; } }
class D31 extends B3 { int b; public boolean equals(Object o) { return o instanceof D31 && ((D31) o).b == b; } } // inst-of-abstract
final class D32 extends B3 { int b; public boolean equals(Object o) { return o instanceof D32 && ((D32) o).b == b; } } // final
class D33 extends B0 { int b; public boolean equals(Object o) { return o instanceof D33 d && d.b == b; } } // pattern
class D34 extends B0 { int b; public boolean equals(Object o) { return o instanceof D34 && Objects.equals(((D34) o).b, b) && ((D34) o).a == a; } } // objects
class D35 extends D34 { public int hashCode() { return 1; } } // none
class D36 extends D35 { public boolean equals(Object o) { return o instanceof D36; } } // grand
class D37 extends HashMap<String, String> { public boolean equals(Object o) { return o instanceof D37; } } // map
class D38 extends ArrayList<String> { public boolean equals(Object o) { return o instanceof D38; } } // list
class D39 extends Date { public boolean equals(Object o) { return o instanceof D39; } } // date
class D40 extends java.io.File { D40() { super("a"); } public boolean equals(Object o) { return o instanceof D40; } } // file
class D41 extends B0 { public boolean equals(D41 o) { return true; } } // covariant
class D42 extends B0 { public boolean equals(Object o) { try { return ((D42) o).a == a; } catch (ClassCastException e) { return false; } } } // cast
class D43 extends B0 { public boolean equals(Object o) { return D43.class.isInstance(o); } } // isinstance
class D44 extends B0 { boolean canEqual(Object o) { return o instanceof D44; } public boolean equals(Object o) { return o instanceof D44 && ((D44) o).canEqual(this) && super.equals(o); } } // canequal
class D45 extends B0 { boolean canEqual(Object o) { return o instanceof D45; } public boolean equals(Object o) { return o instanceof D45 && ((D45) o).canEqual(this); } } // canequal-nosuper
class D46 extends B0 { public boolean equals(Object o) { return o instanceof D46 && eq((D46) o); } boolean eq(D46 x) { return x.a == a; } } // helper
class D47 extends B0 { public boolean equals(Object o) { if (o instanceof D47) { D47 x = (D47) o; return x.a == a; } return super.equals(o); } } // fallback
class D48 extends B0 { public boolean equals(Object o) { if (o instanceof D48) { return true; } return false; } } // ret-true
class F01 { public boolean equals(Object o) { return true; } } // true
class F02 { public boolean equals(Object o) { return false; } } // false
class F03 { public boolean equals(Object o) { throw new UnsupportedOperationException(); } } // throw
class F04 { public boolean equals(Object o) { return hashCode() == o.hashCode(); } } // hash
class F05 { public boolean equals(Object o) { return toString().equals(o.toString()); } } // tostring
class F06 { int a; public boolean equals(Object o) { return ((F06) o).a == a; } } // blindcast
class F07 { int a; public boolean equals(Object o) { return a > 3; } } // field
class F08 { int a; public boolean equals(Object o) { return Objects.equals(this, o); } } // objects
class F09 { int a; public boolean equals(Object o) { return o.getClass().getName().equals(getClass().getName()) && ((F09) o).a == a; } } // names
class F10 { int a; public boolean equals(Object o) { return o.getClass().getName().equals("F10"); } } // name-const
class F11 { int a; public boolean equals(Object o) { return o.getClass() == F11.class && ((F11) o).a == a; } } // class-const
class F12 { int a; public boolean equals(Object o) { return F12.class.equals(o.getClass()) && ((F12) o).a == a; } } // class-const-eq
final class F13 { int a; public boolean equals(Object o) { return o.getClass() == F13.class && ((F13) o).a == a; } } // class-const-final
class F14 { int a; public boolean equals(Object o) { return o.getClass() == String.class; } } // class-other
class F15 { int a; public boolean equals(Object o) { return o != null; } } // nonnull
class F16 { int a; public boolean equals(Object o) { return helper(o); } boolean helper(Object o) { return o instanceof F16; } } // helper
class F17 { int a; public boolean equals(Object o) { return new F17().compareTo(o) == 0; } int compareTo(Object o) { return 1; } } // compareto
class F18 { int a; public boolean equals(Object o) { return super.equals(o); } } // super
class F19 { int a; public boolean equals(Object o) { return this == o; } } // id
class F20 { int a; public boolean equals(Object o) { return o == null; } } // isnull
class F21 { int a; public boolean equals(Object o) { if (o == this) return true; return false; } } // id2
class F22 { int a; public boolean equals(Object o) { System.out.println(); return true; } } // print-true
class F23 { int a; public boolean equals(Object o) { if (a > 3) return true; return true; } } // branch-true
class F24 { int a; public boolean equals(Object o) { boolean r = true; return r; } } // local-true
class F25 { int a; public boolean equals(Object o) { assert o != null; return false; } } // assert-false
interface F26 { boolean equals(Object o); } // iface
class F27 { int a; public boolean equals(Object o) { return F27.class.isInstance(o); } } // isinst
class F28 { int a; public boolean equals(Object o) { return F28.class.isAssignableFrom(o.getClass()); } } // assignable
class F29 { Comparator<Object> a; public boolean equals(Object o) { return a.compare(this, o) == 0; } } // comparator
class F30 { F29 a; public boolean equals(Object o) { return a.equals(o); } } // delegate
class F31 { F29 a; public boolean equals(Object o) { return a == o; } } // field-id
class F32 { int a; public boolean equals(Object o) { return org(this, o); } static boolean org(Object x, Object y) { return true; } } // static-helper
class F33 { public boolean equals(Object o) { return o instanceof String && o.equals("x"); } } // string
class F34 { int a; public int hashCode() { return a; } public boolean equals(Object o) { return o != null && o.hashCode() == a; } } // hashcmp
enum F35 { A; } // enum
class F37 { int a; public boolean equals(Object o) { return getClass().getSimpleName().equals(o.getClass().getSimpleName()); } } // simplenames
class F38 { int a; public boolean equals(Object o) { return getClass().getName() == o.getClass().getName(); } } // names-id
class F39 { int a; public boolean equals(Object o) { String n = o.getClass().getName(); return n.equals("a") && a > 3; } } // name-local
