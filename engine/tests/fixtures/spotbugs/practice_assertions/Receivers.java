import java.util.*;
public class Receivers { public Receivers f; public String s; public int n; static Set<Object> S = new HashSet<>();
    static boolean ok(Object x) { return x != null; }
    static boolean ok2(Object x, Object y) { return x != null; }
    boolean in(Object x) { return x != null; }
    public void a01(Receivers o) { assert ok(this); }
    public void a02(Receivers o) { assert ok(o.f); }
    public void a03(Receivers o) { assert ok(o.f.s); }
    public void a04(Receivers o) { assert S.contains(o.f); }
    public void a05(Receivers o) { assert S.contains(o.f.s); }
    public void a06(Receivers o) { assert in(o.f); }
    public void a07(Receivers o) { assert this.in(this); }
    public void a08(Receivers o) { assert o.f != null; }
    public void a09(Receivers o) { assert o.f == this; }
    public void a10(Receivers o) { assert f == this; }
    public void a11(Receivers o) { assert ok(f); }
    public void a12(Receivers o) { assert ok2(s, this); }
    public void a13() { assert ok(this); }
    public static void a14(Receivers o) { assert ok(o.f); }
    public void a15(Receivers o) { assert S.contains(this); }
    public void a16(Receivers o) { assert "a" + this != null; }
    public void a17(Receivers o) { assert this != null; }
    public void a18(Receivers o) { assert new Receivers().in(this); }
    public void a19(Receivers o) { assert new HashSet<Object>(o.f.hashCode()) != null; }
    public void a20(int[] o) { assert ok(o[0]); }
    public void a21(int[] o) { assert Integer.valueOf(o.length) > 3; }
    public void a22(Receivers o) { assert Integer.valueOf(o.n) > 3; }
    public Receivers() { assert ok(this); }
    public Receivers(Receivers o) { this.s = o.s; this.n = 3; assert o.n > 3; }
    public Receivers(Receivers o, int k) { this.s = o.s; assert k > 3; this.n = 3; }
    public Receivers(Receivers o, String k) { this.s = o.s; assert !k.equals(o.s); }
    public Receivers(int k) { this.n = k; assert k > 0; }
    public void b1(int k) { this.n = k; assert k > 0; }
    public void b2(String k) { this.s = k; assert !k.equals(""); }
    public void b3(String k) { this.s = k; assert ok(k); s = "a"; }
}
