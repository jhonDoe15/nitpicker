public class Sh { int f; byte g; short h; long k; void set(int v) { f = v; g = (byte) v; h = (short) v; k = v; }
  byte a01() { return (byte) (f >>> 7); }
  byte a02() { return (byte) (g >>> 7); }
  byte a03(int a) { return (byte) (a >>> 23); }
  byte a04(int a) { return (byte) (a >>> 8 & 0xff); }
  byte a05(int a) { return (byte) ((a & 0xff00) >>> 8); }
  byte a06(int a) { return (byte) ((a >>> 25) + 1); }
  byte a07(int a, int s) { return (byte) (a >>> s); }
  short a08(int a, int s) { return (short) (a >>> s); }
  short a09(short a, int s) { return (short) (a >>> s); }
  byte a10(int a) { return (byte) (a >>> 0); }
  byte a11(int a) { return (byte) (a >>> 16); }
  byte a12(int a) { return (byte) (a >>> 32); }
  short a13(int a) { return (short) (a >>> 15); }
  short a14(int a) { return (short) (a >>> 17); }
  short a15(int a) { return (short) (a >>> 24); }
  byte a16(short a) { return (byte) (a >>> 9); }
  byte a17(char a) { return (byte) (a >>> 9); }
  byte a18(char a) { return (byte) (a >>> 8); }
  short a19(char a) { return (short) (a >>> 9); }
  byte a20(long a) { return (byte) (int) (a >>> 57); }
  void a21(byte[] b, int i) { b[0] = (byte) (i >>> 25); b[1] = (byte) (i >>> 26); }
  void a22(byte[] b, int i) { b[0] >>>= 1; }
  byte a23(byte a) { a >>>= 1; a >>>= 1; return a; }
  byte a24(int a) { byte b = (byte) (a >>> 25); return b; }
  byte a25(int a) { int c = a >>> 25; return (byte) c; }
  byte a26(byte[] a) { return (byte) (a.length >>> 25); }
  byte a27(byte a) { return (byte) ((a >>> 1) | 3); }
  byte a28(byte a) { return (byte) (a >>> 24); }
  short a29(byte a) { return (short) (a >>> 4); }
  short a30(byte a) { return (short) (a >>> 8); }
  byte a31(int a) { return (byte) ((a * 3) >>> 25); }
  byte a32(int a) { return (byte) ((a >>> 3) >>> 25); }
  byte a33(int a) { return (byte) ((a & 0x7f) >>> 2); }
  byte a34(int a) { return (byte) ((byte) a >>> 2); }
  byte a35(int a) { return (byte) (foo() >>> 2); }
  short a36(int a) { return (short) (foo() >>> 1); }
  int foo() { return f; }
  int b01(int a, int b) { return a << 8 + b; }
  int b02(int a, int b) { return a << 16 + b; }
  int b03(int a, int b) { return a << 3 + b; }
  int b04(int a, int b) { return a << b + 8; }
  int b05(byte a, byte b) { return a << 8 + b; }
  int b06(byte[] a) { return (a[0] & 0xff) << 8 + (a[1] & 0xff); }
  int b07(int a) { return a << 8 + 3; }
  long b08(long a, int b) { return a << 8 + b; }
  int b09(int a, char b) { return a << 8 + b; }
  int b10(int a, int b) { return a << 8 + (b & 0xff); }
  int b11(int a, int b) { return a << 8 + (b & 7); }
  int b12(int a, int b) { return a << 8 - b; }
  int b13(int a, int b) { int s = 8 + b; return a << s; }
  int b14(int a) { return a << 8 + foo(); }
  int b15(int a, String b) { return a << 8 + b.length(); }
  int b16(int a, int b) { return a >> 8 + b; }
  int b17(int a, int b) { return 1 << 8 + b; }
  int b18(int a, int b) { return a << 8 + b + 1; }
  int b19(int a, int b) { return a << (8 + b) | 3; }
  int b20(int a) { return a << 8 + f; }
  int b21(int a) { return (a & 255) << 8 + g; }
  int b22(int a) { return (a & 255) << 8 + (g & 255); }
  int c01(int[] x, int a, int b) { return x[(a + b) >> 1]; }
  int c02(int[] x, int a, int b) { return x[(a + b) >>> 1]; }
  int c03(int[] x, int a, int b) { x[(a + b) / 2] = 3; return 1; }
  int c04(String x, int a, int b) { return x.charAt((a + b) / 2); }
  int c05(int[] x, int a) { return x[(a + 1) / 2]; }
  int c06(int[] x) { return x[(x.length + 1) / 2]; }
  int c07(int[] x, int a, int b) { return x[(a + b) / 2 + 1]; }
  int c08(int[] x, int a, int b) { return x[(a - b) / 2]; }
  int c09(int[] x, int a, int b, int c) { return x[(a + b + c) / 2]; }
  int c10(int[] x, int a, int b) { int m = a + b; return x[m / 2]; }
  int c11(int[] x) { return x[(f + foo()) / 2]; }
  int c12(int[] x, int a, int b) { return x[(a + b) / 3]; }
  int c13(int[][] x, int a, int b) { return x[(a + b) / 2][0]; }
  int c14(int[] x, int a, int b) { int m = (a + b) / 2; if (m > 3) return x[m]; return x[m]; }
  int c15(int[] x, short a, short b) { return x[(a + b) / 2]; }
  int c16(int[] x, int a, int b) { int m = (a + b) / 2; m++; return x[m]; }
  int c17(int[] x) { int a = 0, b = x.length; return x[(a + b) / 2]; }
}
