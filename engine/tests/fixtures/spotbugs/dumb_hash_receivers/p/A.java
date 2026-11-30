package p;
public class A {
    static final String PREFIX = "k";
    Object h1() { return Math.abs(("x" + 1).hashCode()); }
    Object h2() { return Math.abs((PREFIX + 2 + "y").hashCode()); }
    Object h3(int n) { return Math.abs(("x" + n).hashCode()); }
    <T extends Shape & Comparable<T>> Object h4(T c) { return Math.abs(c.hashCode()); }
    Object h5(Shape s) { return Math.abs(s.hashCode()); }
}
