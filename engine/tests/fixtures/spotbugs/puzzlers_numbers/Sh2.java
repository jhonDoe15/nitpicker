class Sh2 {
  byte a01(int i) { return (byte) (i >>> 1); }
  byte a02(int i) { return (byte) (i >>> 9); }
  byte a03(int i) { return (byte) (i >>> 17); }
  byte a04(int i) { return (byte) (i >>> 31); }
  short a05(int i) { return (short) (i >>> 1); }
  short a06(int i) { return (short) (i >>> 8); }
  short a07(int i) { return (short) (i >>> 0); }
  short a08(int i) { return (short) (i >>> 16); }
  byte a09(int i) { i &= 255; return (byte) (i >>> 2); }
  byte a10(int i) { int j = i & 255; return (byte) (j >>> 2); }
  byte a11(int i) { return (byte) ((i & -4) >>> 2); }
  byte a12(int i) { return (byte) ((i & 0x7fffffff) >>> 3); }
  byte a13(int i) { return (byte) (Math.abs(i) >>> 3); }
  byte a14(java.util.List<?> i) { return (byte) (i.size() >>> 3); }
  byte a15(int i) { return (byte) ((i >>> 9)); }
  byte a16(int i) { return (byte) (char) (i >>> 9); }
  byte a17(int i) { return (byte) (int) (i >>> 9); }
  char a18(int i) { return (char) (i >>> 9); }
  byte a19(byte i) { return (byte) (i >>> 0); }
  byte a20(byte i) { return (byte) (i >>> 8); }
  byte a21(byte i) { return (byte) (i >>> 16); }
  short a22(short i) { return (short) (i >>> 16); }
  short a23(short i) { return (short) (i >>> 8); }
  byte a24(Integer i) { return (byte) (i >>> 9); }
  byte a25(int i) { if (i > 0) return (byte) (i >>> 9); return 0; }
  byte a26(int i) { return (byte) (i >>> (3 * 8)); }
  byte a27(int i, int n) { return (byte) (i >>> (n * 8)); }
  byte a28(int i, int n) { return (byte) (i >>> (24 - n)); }
  byte[] a29(int i) { byte[] b = new byte[4]; for (int k = 0; k < 4; k++) { b[k] = (byte) (i >>> (24 - 8 * k)); } return b; }
  byte a30(int i) { return (byte) (0xff & (i >>> 9)); }
  void a31(byte[] b, int o, int v) { b[o] = (byte) (v >>> 8); b[o + 1] = (byte) (v >>> 0); b[o + 2] = (byte) v; }
  byte a32(int i) { byte b = 3; b += i >>> 9; return b; }
  byte a33(int i) { return (byte) -(i >>> 9); }
  byte a34(int i, int n) { return (byte) (i >>> (n << 3)); }
  byte a35(int i, int n) { return (byte) (i >>> (n & 24)); }
  void a36(int i, short s) { s >>>= 3; short t = s; t >>>= i; byte b = 7; b >>>= 1; b >>>= i; }
  byte a37(int i, long n) { return (byte) (i >>> n); }
}
