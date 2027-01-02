package first;
import java.util.*;
class U1 {
    private String a1;
    String a2;
    public String a3;
    protected String a4;
    private int a5;
    private final String a6 = null;
    private String a7 = null;
    private String a8;
    private static String a9;
    private transient String a10;
    private volatile String a11;
    private boolean a12;
    private String[] a13;
    private List<String> a14;
    private Object a15;
    private String _a16;
    @Deprecated private String a17;
    private String a18;
    private String a19;
    private String a20;
    private String a21;
    private long a22;
    private double a23;
    static String a24;
    public static String a25;
    private static int a26;
    void s() {
        a8 = null;
        a21 = null;
    }
    void s2(Object o) {
        a20 = (String) o;
    }
    int r() {
        return a1.length();
    }
    int r2() {
        return a2.length();
    }
    int r3() {
        return a3.length();
    }
    int r4() {
        return a4.length();
    }
    int r5() {
        return a5;
    }
    int r6() {
        return a6.length();
    }
    int r7() {
        return a7.length();
    }
    int r8() {
        return a8.length();
    }
    int r9() {
        return a9.length();
    }
    int r10() {
        return a10.length();
    }
    int r11() {
        return a11.length();
    }
    boolean r12() {
        return a12;
    }
    int r13() {
        return a13.length;
    }
    int r14() {
        for (String s : a14) return 1;
        return 0;
    }
    Object r15() {
        return a15;
    }
    int r16() {
        return _a16.length();
    }
    int r17() {
        return a17.length();
    }
    int r18() {
        if (a18 != null) return a18.length();
        return 0;
    }
    int r19() {
        if (a19 == null) return 0;
        return a19.length();
    }
    int r20() {
        return a20.length();
    }
    Object r21() {
        return a21;
    }
    double r22() {
        return a22 + a23;
    }
    int r24() {
        return a24.length() + a25.length() + a26;
    }
}
class U2 implements java.io.Serializable {
    private String b1;
    int r() {
        return b1.length();
    }
    private String b2 = null;
    int q() {
        return b2.length();
    }
}
class U3 {
    native void n();
    private String c1;
    int r() {
        return c1.length();
    }
}
class U4 {
    private String d1;
    int r() {
        return d1.length();
    }
    Object o = U4.class;
}
class U5 {
    private String e1;
    int r() {
        assert e1 != null;
        return e1.length();
    }
    int r2() {
        return e1.length();
    }
}
class U6 {
    String f1;
    U6 n;
}
class U7 {
    int r(U6 u) {
        return u.f1.length() + u.n.f1.length();
    }
    Object s(U6 u) {
        return u.n;
    }
}
class U8 {
    private String g1;
    int r() {
        synchronized (g1) {
        }
        throw null;
    }
    int t() {
        return g1.length() + g1.length();
    }
}
abstract class U9 {
    protected String h1;
    String h2;
    public String h3;
    String h4;
}
class U10 extends U9 {
    int r() {
        return h1.length() + h2.length() + h3.length();
    }
    void w() {
        h4 = null;
    }
    int e() {
        return h4.length();
    }
}
class U11<T> {
    private T i1;
    private Map<String, T> i2;
    Object r() {
        return i1;
    }
    Object q() {
        return i2.get("a");
    }
}
class U12 {
    private Runnable j1;
    void r() {
        Runnable x = () -> j1.run();
        x.run();
    }
    void z() {
        new Object() {
            void q() {
                j1.run();
            }
        }
        .q();
    }
}
class U13 {
    private String k1;
    void r() {
        System.out.println(k1);
    }
    String k2;
    void r2() {
        String s = k2;
        System.out.println(s.length());
    }
}
class U14 {
    String l1;
    U14(String s) {
        l1 = l1;
    }
    int r() {
        return l1.length();
    }
}
enum U15 {
    A;
    private String m1;
    int r() {
        return m1.length();
    }
}
class U16 {
    interface M {
        String get();
    }
    private M m;
    private M n = null;
    String r() {
        return m.get();
    }
    String r2() {
        return n.get();
    }
}
class U17 {
    private boolean b;
    private int i = 0;
    private boolean c = false;
    private Integer w;
    int r() {
        return b || c ? i : 0;
    }
    int q() {
        return w;
    }
}
class U18 {
    private String s = "x".length() > 1 ? null : null;
    int q() {
        return s.length();
    }
    private String t;
    U18() {
        t = null;
    }
    int z() {
        return t.length();
    }
    void set(String n) {
        t = n;
    }
}
