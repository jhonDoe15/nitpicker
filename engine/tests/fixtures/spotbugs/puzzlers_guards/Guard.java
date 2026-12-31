public class Guard { int f; void set(int v) { f = v; } int foo() { return f; }
  boolean a01(int i) { return i > 0 && i < 0; }
  boolean a02(int i) { return i >= 0 && i >= 0; }
  boolean a03(int i, boolean q) { return i > 0 && q && i == -1; }
  boolean a04(int i) { return i < 0 || i == -1; }
  boolean a05(int i) { return i <= 0 || i < 0; }
  boolean a06(int i) { if (!(i < 0)) return i == -1; return false; }
  boolean a07(int i) { if (!(i > 0)) return true; return i == -1; }
  boolean a08(int i) { do { i--; } while (i > 0); return i == -1; }
  boolean a09(int i) { do { i--; } while (i < 0); return i == -1; }
  boolean a10(int i) { boolean b = i > 0 && i == -1; return b; }
  void a11(int i) { foo2(i >= 0 && i == -2); }
  void foo2(boolean b) { }
  boolean a12(int i, boolean q) { return (i > 0 || q) && i == -1; }
  boolean a13(int i, boolean q) { return (q || i > 0) && i == -1; }
  boolean a14(int i, boolean q) { return (q && i > 0) || i == -1; }
  boolean a15(int i, boolean q) { return (i < 0 || q) || i == -1; }
  boolean a16(int i, boolean q) { return i >= 0 ? i == -1 : i == -2; }
  boolean a17(int i, boolean q) { return i < 0 ? i == -1 : i == -2; }
  boolean a18(int i, boolean q) { return !(i >= 0 && i == -1); }
  boolean a19(int i, boolean q) { return !(i < 0) && i == -1; }
  boolean a20(int i, boolean q) { return !(i < 0 && q) && i == -1; }
  void a21(int i) { if (i < 0 || i % 2 == 1) f++; if (i < 0 || q(i) && i == -1) f--; }
  boolean q(int i) { return f > i; }
  boolean a22(int i) { if (i < 0) throw new IllegalArgumentException(); return i == -1; }
  boolean a23(int i) { while (!(i <= 0)) { if (i == -3) return true; i--; } return false; }
  boolean a24(short i) { assert i >= 0 && i == -1; return false; }
  boolean a25(int i, boolean q) { if (i > 0 == q) return i == -1; return false; }
}
