package shared;
public class Pr { int f; void set(int v) { f = v; } int foo() { return f; }
  private static int v1; public void m1() { v1 = 1; } int r1() { return v1; } // pub
  private static int v2; void m2() { v2 = 1; } int r2() { return v2; } // pkg
  private static int v3; private void m3() { v3 = 1; } int r3() { return v3; } // priv
  private static int v4; public synchronized void m4() { v4 = 1; } int r4() { return v4; } // sync
  private static int v5; public void m5() { v5++; } int r5() { return v5; } // inc
  private static int v6; public void m6() { v6 += 2; } int r6() { return v6; } // plus
  private static int v7; public void m7(int x) { v7 = x; } int r7() { return v7; } // param
  private static int v8; public void m8() { if (v8 == 0) v8 = 3; } int r8() { return v8; } // guard
  private static int v9; public void m9() { if (v9 != 0) v9 = 3; } int r9() { return v9; } // cond
  private static int v10; public void m10() { v10 = (int) System.nanoTime(); } int r10() { return v10; } // time
  private static int v11; public void m11() { v11 = foo(); } int r11() { return v11; } // call
  private static int v12; public void m12() { v12 = f; } int r12() { return v12; } // field
  private static int v13; public void m13() { v13 = 1; v13 = 2; } int r13() { return v13; } // twice
  private static int v14; public void m14() { int k = v14 = 2; } int r14() { return v14; } // chain
  private static int v15; public void m15() { foo(); v15 = 2; } int r15() { return v15; } // after
  private static int v16; public void m16() { v16 = 2; foo(); } int r16() { return v16; } // callme
  private static int v17; public void m17() { synchronized (this) { v17 = 2; } } int r17() { return v17; } // block
  private static int v18; public void m18() { synchronized (getClass()) { v18 = 2; } } int r18() { return v18; } // cls
  private static int v19; public int m19() { int k = v19; v19 = 2; return k; } int r19() { return v19; } // readfirst
  private static int v20; public int m20() { v20 = 2; return v20; } int r20() { return v20; } // readafter
  private static int v21; public final void m21() { v21 = 2; } int r21() { return v21; } // final
  private static int v22; public void m22() { try { foo(); } finally { v22 = 2; } } int r22() { return v22; } // fin
  private static int v23; public void m23() { if (f > 3) v23 = 2; } int r23() { return v23; } // iff
  private static int v24; public void m24() { while (f > 3) v24 = 2; } int r24() { return v24; } // loop
  private static int v25; public void m25() throws Exception { v25 = 2; } int r25() { return v25; } // thr
}
