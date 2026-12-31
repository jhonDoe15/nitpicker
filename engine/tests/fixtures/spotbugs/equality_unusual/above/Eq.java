package above;
import java.util.*;
class B0 { int a; public boolean equals(Object o) { return o instanceof B0 && ((B0) o).a == a; } public int hashCode() { return a; } }
class M0 extends B0 { }
class D01 extends M0 { public boolean equals(Object o) { return o instanceof D01; } } // grand-plain
class M1 extends B0 { public boolean equals(Object o) { return o instanceof M1 && ((M1) o).a == 1; } } // mid
class D02 extends M1 { public boolean equals(Object o) { return o instanceof D02; } } // of-overrider
class M2 extends M1 { }
class D03 extends M2 { public boolean equals(Object o) { return o instanceof D03; } } // grand-of-overrider
class M3 extends B0 { public int hashCode() { return 1; } }
class D04 extends M3 { public boolean equals(Object o) { return o instanceof D04; } } // grand-hash
final class D05 extends B0 { public boolean equals(Object o) { return o instanceof D05; } } // final
abstract class D06 extends B0 { public boolean equals(Object o) { return o instanceof D06; } } // abstract-sub
class D07 extends B0 { public boolean equals(Object o) { return o instanceof D07 || super.equals(o); } } // super-or
class D08 extends B0 { public boolean equals(Object o) { return o instanceof D08 && new B0().equals(o); } } // other-equals
class D09 extends B0 { public boolean equals(Object o) { if (o instanceof D08) return false; return o instanceof D09; } } // two-inst
class D10 extends B0 { public boolean equals(Object o) { return o instanceof D09; } } // other-inst
class D11 extends B0 { public boolean equals(Object o) { return o instanceof Object && getClass() == o.getClass() && o instanceof D11; } } // inst-and-getclass
class D12 extends B0 { public final boolean equals(Object o) { return o instanceof D12; } } // final-method
class B4 { int a; public boolean equals(Object o) { if (o == null) return false; try { return ((B4) o).a == a; } catch (ClassCastException e) { return false; } } public int hashCode() { return a; } }
class D13 extends B4 { public boolean equals(Object o) { return o instanceof D13; } } // of-cast
class B5 { int a; public boolean equals(Object o) { if (this == o) return true; if (!(o instanceof B5)) return false; return ((B5) o).a == a; } public int hashCode() { return a; } }
class D14 extends B5 { public boolean equals(Object o) { return o instanceof D14; } } // of-this-first
class B6 { int a; public boolean equals(Object o) { return o instanceof B6 && o.getClass() == getClass(); } public int hashCode() { return a; } }
class D15 extends B6 { public boolean equals(Object o) { return o instanceof D15; } } // of-inst-getclass
class B7 { int a; public boolean equals(Object o) { return B7.class.isInstance(o); } public int hashCode() { return a; } }
class D16 extends B7 { public boolean equals(Object o) { return o instanceof D16; } } // of-isinstance
class B8 { int a; public boolean equals(Object o) { return o instanceof Comparable && a == 3; } public int hashCode() { return a; } }
class D17 extends B8 { public boolean equals(Object o) { return o instanceof D17; } } // of-inst-iface
class D18 extends Exception { public boolean equals(Object o) { return o instanceof D18; } } // exception
class D19 extends Thread { public boolean equals(Object o) { return o instanceof D19; } } // thread
class D20 extends java.awt.Point { public boolean equals(Object o) { return o instanceof D20; } } // point
class D21 extends java.math.BigDecimal { D21() { super("1"); } public boolean equals(Object o) { return o instanceof D21; } } // bigdecimal
class D22 extends java.sql.Timestamp { D22() { super(1); } public boolean equals(Object o) { return o instanceof D22; } } // timestamp
class D23 extends java.util.concurrent.atomic.AtomicInteger { public boolean equals(Object o) { return o instanceof D23; } } // atomic
class D24 extends Properties { public boolean equals(Object o) { return o instanceof D24; } } // properties
class D25 extends TreeMap<String, String> { public boolean equals(Object o) { return o instanceof D25; } } // treemap
class D26 extends Vector<String> { public boolean equals(Object o) { return o instanceof D26; } } // vector
class D27 extends javax.swing.text.SimpleAttributeSet { public boolean equals(Object o) { return o instanceof D27; } } // swing
class D28 extends java.security.cert.CertPath { D28() { super("x"); } public Iterator<String> getEncodings() { return null; } public byte[] getEncoded() { return null; } public byte[] getEncoded(String s) { return null; } public List<? extends java.security.cert.Certificate> getCertificates() { return null; } public boolean equals(Object o) { return o instanceof D28; } } // abstract-jdk
class D29 extends B0 { static class N extends B0 { public boolean equals(Object o) { return o instanceof N; } } } // -
class N1 { Object z = new B0() { public boolean equals(Object o) { return o instanceof B0; } }; } // anon
class D30 extends B0 { public boolean equals(Object o) { boolean r = o instanceof D30; Runnable q = () -> System.out.println(super.hashCode()); return r; } } // superhash
class D31 extends B0 { public boolean equals(Object o) { Runnable q = () -> { boolean z = super.equals(o); }; return o instanceof D31; } } // super-lambda
class D32 extends B0 { public boolean equals(Object o) { D32 x = (D32) o; return x.a == a; } } // blindcast
class D33 extends B0 { public boolean equals(Object o) { if (o == null) return false; if (o.getClass() == D33.class) return true; return o instanceof D33; } } // classconst-inst
class D34 extends B0 { public boolean equals(Object o) { return true; } } // true
class D35 extends B0 { public boolean equals(Object o) { return o instanceof D35 && ((D35) o).equals((B0) this); } } // calls-eq
class D36 extends B0 implements Comparable<D36> { public int compareTo(D36 o) { return 0; } public boolean equals(Object o) { return o instanceof D36 && compareTo((D36) o) == 0; } } // cmp
class D37 extends B0 { public boolean equals(Object other) { if (!(other instanceof D37)) { return false; } if (!super.equals(other)) return false; return true; } } // ok
class F01 { int a; public boolean equals(Object o) { return hashCode() == ((Object) o).hashCode() && toString() == null; } } // x
class F02 { int a; public boolean equals(Object o) { return help(o, 3); } boolean help(Object o, int k) { return true; } } // two-arg-inst
class F03 { int a; public boolean equals(Object o) { return help(o, this); } static boolean help(Object o, Object k) { return true; } } // static-swap
class F04 { int a; public boolean equals(Object o) { return help(3, o); } static boolean help(int o, Object k) { return true; } } // static-int
class F05 { int a; public boolean equals(Object o) { return help(o); } static boolean help(Object k) { return true; } } // static-one
class F06 { int a; public boolean equals(Object o) { return a == 3 && new HashMap<>().equals(o); } } // map-equals
class F07 { int a; public boolean equals(Object o) { return Arrays.equals(new int[3], new int[3]); } } // arrays-equals
class F08 { int a; public boolean equals(Object o) { return "a".equalsIgnoreCase(o.toString()); } } // eqic
class F09 { int a; public boolean equals(Object o) { return isEqual(o); } boolean isEqual(Object o) { return true; } } // isEqual
class F10 { int a; public boolean equals(Object o) { return equalsOther(o); } boolean equalsOther(Object o) { return true; } } // equalsOther
class F11 { int a; public boolean equals(Object o) { return this.equals((F11) o); } boolean equals(F11 o) { return true; } } // typed
class F12 { int a; public boolean equals(Object o) { return o.getClass() == getClass(); } } // getclass
class F13 { int a; public boolean equals(Object o) { return getClass().equals(o.getClass()); } } // getclass-eq
class F14 { int a; public boolean equals(Object o) { return getClass().isInstance(o); } } // getclass-isinst
class F15 { int a; public boolean equals(Object o) { return ((F12) o).a == a; } } // cast-other
class F16 { int a; public boolean equals(Object o) { return ((Comparable) o).compareTo(this) == 0; } } // cast-iface
class F17 { int a; public boolean equals(Object o) { return a == 1 ? this == o : false; } } // tern-id
class F18 { int a; public boolean equals(Object o) { F18 x = this; return x == o; } } // alias-id
class F19 { int a; public boolean equals(Object o) { return o != this; } } // not-this
class F20 { int a; public boolean equals(Object o) { return !(o == null); } } // x2
class F21 { int a; public boolean equals(Object o) { Object p = o; return p instanceof F21; } } // local-inst
class F22 { int a; public boolean equals(Object o) { if (1 > 0) return true; return false; } } // const-if
class F23 { int a; public boolean equals(Object o) { return a == 3 || true; } } // or-true
class F24 { int a; public boolean equals(Object o) { hashCode(); return false; } } // call-false
class F25 { int a; public boolean equals(Object o) { if (o == null) { return false; } return false; } } // two-false
class F26 { int a; public boolean equals(Object o) { if (o == null) { return false; } throw new IllegalStateException(); } } // false-throw
class F27 { int a; public boolean equals(Object o) { return !true; } } // not-true
class F28 { static final boolean K = true; public boolean equals(Object o) { return K; } } // const
abstract class F29 { public abstract boolean equals(Object o); } // abstract
class F30 { public boolean equals(Object o) { return F30.class == o.getClass(); } } // rev-const
class F31 { public boolean equals(Object o) { Class<?> c = o.getClass(); return c == F31.class; } } // local-const
class F32 { public boolean equals(Object o) { if (o.getClass() != F32.class) return false; return getClass() == o.getClass(); } } // both
class F33 { public boolean equals(Object o) { return o != null && F33.class.getName().equals(o.getClass().getName()); } } // const-name
class F34 { public boolean equals(Object o) { return getClass().getName().equals(o.getClass().getName()); } } // names-rev
class F35 { public boolean equals(Object o) { String a = getClass().getName(), b = o.getClass().getName(); return a.equals(b); } } // names-local
class F36 { public boolean equals(Object o) { return getClass().toString().equals(o.getClass().toString()); } } // tostr
class F37 { public boolean equals(Object o) { return getClass().getCanonicalName().equals(o.getClass().getCanonicalName()); } } // canon
class F38 { String n(Object x) { return x.getClass().getName().equals(getClass().getName()) ? "a" : ""; } } // not-in-equals
class F39 { public boolean equals(Object o) { return o.getClass().equals(F39.class) || o instanceof F38; } } // const-or
