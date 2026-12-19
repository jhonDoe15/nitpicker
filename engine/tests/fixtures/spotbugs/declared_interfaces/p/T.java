package p;
interface I2 {}
class Z implements I2 {}
class Y extends Z {}
class X1 extends Y implements I2 {}
abstract class X2 extends java.io.FilterInputStream implements java.io.Closeable { X2() { super(null); } }
class X3 extends Exception implements java.io.Serializable, Comparable<X3> { public int compareTo(X3 o) { return 0; } }
abstract class X4 extends java.util.AbstractList<String> implements java.util.Collection<String>, java.util.List<String> {}
