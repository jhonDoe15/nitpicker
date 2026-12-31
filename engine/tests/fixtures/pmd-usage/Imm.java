package a.imm;

import lombok.*;

class Imm {
    private int a = 1;
    private int b;
    private int c;
    private int d = 2;
    private int e;
    private int f, g = 3;
    private final int h = 1;
    private static int i = 1;
    private volatile int j = 1;
    private int k;
    private int l;
    private int m;
    private int n;
    private int o;
    private int p;
    int q = 1;
    private int r;
    private int s;
    private int t;
    private int u;
    private int v = 1;
    @Setter private int w = 1;
    private int x;
    private int[] y = new int[1];
    private int z;
    Imm() {
        b = 1; c = 1; d = 1; this.k = 1; l = 1; l = 2; m++; if (b > 0) n = 1; o = 1; new Runnable() { public void run() { o = 2; } };
        Runnable run = () -> r = 1;
        if (b > 0) { s = 1; } else { s = 2; }
        use(); t = 1; u += 1; for (;;) { x = 1; if (x > 2) break; } y[0] = 1;
        try { z = 1; } catch (RuntimeException e) { z = 2; }
    }
    void use() { c = 2; p = 1; int zz = a + b + g + v; }
}
class Two {
    private int a;
    private int b;
    private int c;
    private int d;
    private int e;
    private int f;
    Two() { a = 1; b = 1; d = 1; this(1); }
    Two(int x) { a = x; c = 1; if (x > 1) return; d = 2; }
    Two(String s) { this(1); }
    { e = 1; }
    Two(Two o) { a = o.a; o.f = 1; b = 1; c = 2; d = 3; throw new RuntimeException(); }
}
class Three {
    private int a;
    private int b;
    private int c;
    Three() { a = 1; b = a; run(); c = 1; }
    void run() { }
    class In { private int z; public int pub = 1; In() { z = 1; a = 2; } }
    private class Pr { public int pub = 1; int pack; protected int prot; Pr() { pack = 1; prot = 1; } void m() { prot = 2; } }
    private static class Ps { public int pub; Ps() { this.pub = 1; } }
}
@Data class Lom { private int a = 1; }
@lombok.Value class Lom2 { private int a = 1; }
@Getter class Lom3 { private int a = 1; }
class Loc {
    void m() {
        class L { public int a = 1; int b; L() { b = 1; } }
        new Object() { int a = 1; int b; { b = 1; } void f() { } };
    }
    private boolean flag;
    Loc() { while (true) { flag = true; break; } }
}
enum En { A, B; private int a = 1; private int b; En() { b = 1; } }
record Rec(int a) { private static int z = 1; }
class Loopy {
    private int a; private int b; private int c; private int d; private int e = 1; private int f = 1;
    Loopy(int n) { for (int i = 0; i < n; i++) { a = i; } while (n > 0) { b = 1; } do { c = 1; } while (n > 0); switch (n) { case 1: d = 1; break; default: d = 2; } e = 2; f = f + 1; }
}
class Leak {
    private int a; private int b; private Leak me;
    Leak() { a = 1; hand(this); b = 1; me = this; }
    static void hand(Leak l) { }
}
class NoWrite { private int a; private String b = null; private Object c = new Object(), d; int e() { return a; } }
class Paren { private int a; private int b; Paren() { (a) = 1; (this).b = 2; } }
