import java.util.*;
public class Neg { int f; void set(int v) { f = v; } int foo() { return f; }
  boolean a01(int n) { int i = n; return i > 0 && i % 2 == 1; }
  boolean a03(int i) { for (; i > 0; i--) { if (i % 2 == 1) return true; } return false; }
  boolean a04(int n) { for (int i = foo(); i > 0; i--) { if (i % 2 == 1) return true; } return false; }
  boolean a05(int i) { while (i > 0) { i--; if (i % 2 == 1) return true; } return false; }
  boolean a06(int i) { while (i > 0) { if (i % 2 == 1) f++; i /= 2; } return false; }
  boolean a07(int i) { while (i > 0) { if (i % 2 == 1) { f++; } else { f--; } i = i / 2; } return false; }
  boolean a08(int i) { if (i > 0) { f++; } return i % 2 == 1; }
  boolean a09(int i, boolean q) { if (i > 0) { if (q) f++; return i % 2 == 1; } return false; }
  boolean a10(int i, boolean q) { if (i > 0) { if (q) f++; else f--; return i % 2 == 1; } return false; }
  boolean a11(int i) { if (i > 0) { try { foo(); return i % 2 == 1; } catch (Exception e) { return i % 2 == 1; } } return false; }
  boolean a12(int i) { if (i >= 0) { int j = i; return j % 2 == 1; } return false; }
  boolean a13(int i) { int j = i; if (i >= 0) { return j % 2 == 1; } return false; }
  boolean a14(int i) { if (i >= 0) { for (int k = 0; k < 3; k++) if (i % 2 == 1) f++; } return false; }
  boolean a15(int i) { if (foo() > 0) { return foo() % 2 == 1; } return false; }
  boolean a16(int i) { int k = foo(); if (k > 0) { return k % 2 == 1; } return false; }
  boolean a17(int i) { return i >= 0 && (i + 1) % 2 == 1; }
  boolean a18(int i) { return i < 0 ? i % 2 == 1 : i % 2 == 1; }
  boolean a19(int i) { if (!(i < 0)) return i % 2 == 1; return false; }
  boolean a20(int i) { if (i < 0) f++; else return i % 2 == 1; return false; }
  boolean a21(int i) { if (0 <= i) return i % 2 == 1; return false; }
  boolean a22(int i, boolean q) { if (q || i > 0) return i % 2 == 1; return false; }
  boolean a23(int i, boolean q) { if (i > 0 || q) return i % 2 == 1; return false; }
  boolean a24(int i) { if (i < 0 || i % 2 == 1) return true; return false; }
  boolean a25(int i) { if (i > 0) { i = foo(); return i % 2 == 1; } return false; }
  boolean a26(int[] a) { if (a[0] > 0) { return a[0] % 2 == 1; } return false; }
  boolean a27() { if (f > 0) { return f % 2 == 1; } return false; }
  boolean a28() { int k = f; if (k > 0) { return k % 2 == 1; } return false; }
  boolean a29(String s) { if (s.length() > 0) { return s.length() % 2 == 1; } return false; }
  boolean a30(int i) { if (i > 0) { Runnable r = () -> { if (i % 2 == 1) foo(); }; r.run(); } return false; }
  boolean a31(short i) { return i > 0 && i % 2 == 1; }
  boolean a32(Integer i) { return i > 0 && i % 2 == 1; }
  boolean a33(int i) { if (i > 0) { switch (f) { case 1: return i % 2 == 1; default: return i % 2 != 1; } } return false; }
  boolean a34(int i) { return i > 0 && f > 3 && f < 9 && i % 2 == 1; }
  boolean a35(int i, boolean a, boolean b) { return i > 0 && (a || b) && i % 2 == 1; }
  boolean a36(int i) { do { if (i % 2 == 1) f++; i--; } while (i > 0); return false; }
  boolean a37(int i) { while (true) { if (i <= 0) break; if (i % 2 == 1) f++; i--; } return false; }
  boolean a38(int i) { if (i <= 0) { f++; } else { f--; } if (i >= 0) { if (i > 3) { return i % 2 == 1; } } return false; }
  boolean b01(List<?> l) { int j = l.size(); j++; return j % 2 == 1; }
  boolean b02(List<?> l) { int j = l.size(); if (f > 3) j = 7; return j % 2 == 1; }
  boolean b03(int i) { int j = Math.abs(i); if (f > 3) j = 7; return j % 2 == 1; }
  boolean b04(int i) { int j = 0; j = Math.abs(i); return j % 2 == 1; }
  boolean b05(char i) { int j = i; j++; return j % 2 == 1; }
  boolean b06(char i) { return i++ % 2 == 1; }
  boolean b07(char i) { return (int) i % 2 == 1; }
  boolean b08(int i) { return StrictMath.abs(i) % 2 == 1; }
  boolean b09(int i) { return (Math.abs(i)) / 2 % 2 == 1; }
  boolean b10(int[] i) { int j = i.length; return j % 2 == 1; }
  boolean b11(int i) { return (i & 255 & i) % 2 == 1; }
  boolean b12(int i) { i &= 7; return i % 2 == 1; }
  boolean b13(int i) { return (i = i & 7) % 2 == 1; }
  boolean b14(int i) { return Integer.bitCount(i) % 2 == 1; }
  boolean b15(int i) { int j; if (i > 3) j = 4; else j = 5; return j % 2 == 1; }
  boolean b16(int i, boolean q) { return (q ? i & 7 : i & 3) % 2 == 1; }
  boolean b17(char[] c) { for (char x : c) if (x % 2 == 1) return true; return false; }
  boolean b18(char[] c) { for (int x : c) if (x % 2 == 1) return true; return false; }
  boolean b19(int[] c) { for (int x : c) if (x % 2 == 1) return true; return false; }
  boolean b20(byte c) { return (c & 0xff) % 2 == 1; }
  boolean b21(int i, boolean q) { int j = i & 7; if (q) j = i & 3; return j % 2 == 1; }
  boolean b24(boolean q) { int c = 0; if (q) c++; return c % 2 == 1; }
  boolean b26(int i) { return i % (1 + 1) == 1; }
  int K = 2; final int L = 2; static final int M = 2;
  boolean b27(int i) { return i % K == 1; }
  boolean b28(int i) { return i % L == 1; }
  boolean b29(int i) { return i % M == 1; }
  boolean b30(int i) { return (i % 2 == 1) == (f % 2 == 1); }
  boolean b31(int i) { return ((i % 2)) != 1; }
  Boolean b32(int i) { return i % 2 == 1 ? null : true; }
  static boolean b33 = foo2() % 2 == 1; static int foo2() { return M; }
  boolean b34 = f % 2 == 1; Neg() { } Neg(int k) { }
}
