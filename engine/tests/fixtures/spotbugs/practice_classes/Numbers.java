public class Numbers {
    int n; long l; String s; byte b; short h; char c; double d; float f;
    Object i1() { return new Integer(3); }
    Object i2() { return new Integer(n); }
    Object i3() { return new Integer(300); }
    Object i4() { return new Integer(-129); }
    Object i5() { return new Integer("3"); }
    Object i6() { return new Integer(s); }
    Object l1() { return new Long(3); }
    Object l2() { return new Long(l); }
    Object l3() { return new Long(300L); }
    Object l4() { return new Long(s); }
    Object l5() { return new Long(n); }
    Object b1() { return new Byte((byte) 3); }
    Object b2() { return new Byte(b); }
    Object b3() { return new Byte(s); }
    Object h1() { return new Short((short) 3); }
    Object h2() { return new Short(h); }
    Object h3() { return new Short(s); }
    Object c1() { return new Character('a'); }
    Object c2() { return new Character(c); }
    Object d1() { return new Double(1.0); }
    Object d2() { return new Double(d); }
    Object d3() { return new Double(s); }
    Object f1() { return new Float(1.0f); }
    Object f2() { return new Float(1.0); }
    Object f3() { return new Float(s); }
    Object f4() { return new Float(f); }
    Object bo() { return new Boolean(true); }
    Object bo2() { return new Boolean(s); }
    void lines() {
        Object x = new Integer(1);
        Object y = new Integer(2);
        Object z = new Integer(
            n);
        Object w = new Integer(n + 3);
        final int q = 5;
        Object v = new Integer(q);
        Object u = new Integer(1000), t = new Integer(3);
        System.out.println(w);
    }
    static final Integer CONST = new Integer(3);
    Integer field = new Integer(n);
    int unboxed() { return new Integer(n).intValue(); }
    int hash() { return new Long(l).hashCode(); }
    String str() { return new Integer(n).toString(); }
    Runnable r = () -> { Object x = new Integer(3); };
    boolean eq(Object o) { return new Integer(3).equals(o); }
    int cmp(Integer o) { return new Integer(n).compareTo(o); }
    void mixed() { Object x = new Integer(1); Object y = new Integer("1"); Object z = new Integer(4); }
    static final int BIG = 4000;
    void constant() { Object x = new Integer(BIG); }
    void constantLocal() { int big = 4000; Object x = new Integer(big); }
    void bigLong() { Object x = new Long(4000L); }
    void bigShort() { Object x = new Short((short) 4000); }
    void negative() { Object x = new Integer(-5); }
    void edge() { Object x = new Integer(127); }
    void over() { Object x = new Integer(128); }
    void under() { Object x = new Integer(-128); }
    void max() { Object x = new Integer(Integer.MAX_VALUE); }
    void hex() { Object x = new Integer(0xffff); }
    void argument(int q) { System.out.println(new Integer(q)); }
    Numbers() { Object x = new Integer(n); }
    Numbers(int a) { Object x = new Long(a); }
}
