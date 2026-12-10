package p;
public class Q3 {
    X x; boolean c, d; int k; @Nullable Object nf; String str;
    void report(String s) {}
    int r1() { Object y = x.nul(); if (y instanceof String) { return 0; } return y.hashCode(); }
    int r2() { if (nf instanceof String) { return 0; } return nf.hashCode(); }
    int r3(Object m) { if (m == null) { report("n"); } if (m instanceof String) { return ((String) m).length(); } else { return m.hashCode(); } }
    int r4(Object m) { if (m == null) { report("n"); } if (!(m instanceof String)) { return m.hashCode(); } return 0; }
    int r5(Object m) { if (m == null) { report("n"); } if (m instanceof String s) { return s.length(); } return m.hashCode(); }
    int r6(Object m) { if (m == null) { report("n"); } if (m instanceof String) { k++; } return m.hashCode(); }
    int r7(Object m) { if (m != null) { k++; } if (m instanceof String) { return 0; } return m.hashCode(); }
    int r8(Object m) { Object z = c ? m : null; if (z instanceof String) { return 0; } return z.hashCode(); }
    int r9(Object m) { if (m == null) { report("n"); } if (m instanceof String || c) { return 0; } return m.hashCode(); }
    int r10(Object m) { if (m == null) { report("n"); } if (c || m instanceof String) { return 0; } return m.hashCode(); }
    int r11(Object m) { if (m == null) { report("n"); } return m instanceof String ? 0 : m.hashCode(); }
    int r12(Object m) { if (m == null) { report("n"); } if (m instanceof String) { return 0; } if (m instanceof Integer) { return 1; } return m.hashCode(); }
    int r13(Object m) { if (m == null) { report("n"); } if (m instanceof String) { return 0; } X.use(m); return m.hashCode(); }
    int w1(X y) { X z = null; switch (k) { case 1: z = y; break; default: break; } return z.foo(); }
    int w2(X y) { X z = null; switch (k) { case 1: z = y; break; default: k++; } return z.foo(); }
    int w3(X y) { X z = null; switch (k) { case 1: z = y; break; } return z.foo(); }
    int w4(X y) { X z = null; switch (k) { case 1: z = y; break; case 2: break; } return z.foo(); }
    int w5(X y) { X z = null; switch (k) { case 1 -> z = y; default -> { } } return z.foo(); }
    int w6(X y) { X z = null; switch (str) { case "a": z = y; break; default: break; } return z.foo(); }
    int w7(X y) { if (y == null) { report("n"); } switch (k) { case 1: return 0; default: break; } return y.foo(); }
    int w8(X y) { X z = null; switch (k) { case 1: z = y; break; case 2: k++; break; default: break; } return z.foo(); }
    int w9(X y) { X z = null; switch (k) { default: break; case 1: z = y; break; } return z.foo(); }
    int w10(X y) { X z = null; switch (k) { case 1: case 2: z = y; break; default: break; } return z.foo(); }
}
