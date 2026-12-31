package shared;
public class Un { int f; void set(int v) { f = v; } int foo() { return f; }
  static int v1; public void m1() { v1 = 1; } // pub
  static int v2; void m2() { v2 = 1; } // pkg
  static int v3; private void m3() { v3 = 1; } // priv
  static int v4; public synchronized void m4() { v4 = 1; } // sync
  static int v5; public void m5() { v5++; } // inc
  static int v6; public void m6() { v6 += 2; } // plus
  static int v7; public void m7(int x) { v7 = x; } // param
  static int v8; public void m8() { if (v8 == 0) v8 = 3; } // guard
  static int v9; public void m9() { if (v9 != 0) v9 = 3; } // cond
  static int v10; public void m10() { v10 = (int) System.nanoTime(); } // time
  static int v11; public void m11() { v11 = foo(); } // call
  static int v12; public void m12() { v12 = f; } // field
  static int v13; public void m13() { v13 = 1; v13 = 2; } // twice
  static int v14; public void m14() { int k = v14 = 2; } // chain
  static int v15; public void m15() { foo(); v15 = 2; } // after
  static int v16; public void m16() { v16 = 2; foo(); } // callme
  static int v17; public void m17() { synchronized (this) { v17 = 2; } } // block
  static int v18; public void m18() { synchronized (getClass()) { v18 = 2; } } // cls
  static int v19; public int m19() { int k = v19; v19 = 2; return k; } // readfirst
  static int v20; public int m20() { v20 = 2; return v20; } // readafter
  static int v21; public final void m21() { v21 = 2; } // final
  static int v22; public void m22() { try { foo(); } finally { v22 = 2; } } // fin
  static int v23; public void m23() { if (f > 3) v23 = 2; } // iff
  static int v24; public void m24() { while (f > 3) v24 = 2; } // loop
  static int v25; public void m25() throws Exception { v25 = 2; } // thr
}
