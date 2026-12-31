import java.util.*;
public class Odd { int f; long g; static int s; Integer w; List<String> l; byte[] by; char[] cs; void set(int v, List<String> q, byte[] b, char[] c) { f = v; g = v; s = v; w = v; l = q; by = b; cs = c; }
  boolean a01() { return f % 2 == 1; }
  boolean a02() { return s % 2 == 1; }
  boolean a03(int i) { return i > 0 && i % 2 == 1; }
  boolean a04(int i, boolean q) { return q && i % 2 == 1; }
  boolean a05(int i) { return i != 3 && i % 2 == 1; }
  boolean a06(int i) { if (i < 0) return false; return i % 2 == 1; }
  boolean a07(int i) { if (i >= 0) { return i % 2 == 1; } return false; }
  boolean a08(int i) { if (i == 0) return false; return i % 2 == 1; }
  boolean a09(int i, int j) { return i > j && i % 2 == 1; }
  boolean a10(int i) { i = i + 3; return i % 2 == 1; }
  boolean a11(int i) { int j = i; return j % 2 == 1; }
  boolean a12() { int j = l.size(); return j % 2 == 1; }
  boolean a13() { return l.size() / 2 % 2 == 1; }
  boolean a14() { return (l.size() - 1) % 2 == 1; }
  boolean a15() { return (l.size() + 1) % 2 == 1; }
  boolean a16() { return by[0] % 2 == 1; }
  boolean a17() { return cs[0] % 2 == 1; }
  boolean a18() { return cs.length % 2 == 1; }
  boolean a19() { return w % 2 == 1; }
  boolean a20() { return (int) g % 2 == 1; }
  boolean a22(StringBuilder b) { return b.length() % 2 == 1; }
  boolean a23(Map<?, ?> b) { return b.size() % 2 == 1; }
  boolean a24(Object b) { return b.hashCode() % 2 == 1; }
  boolean a25() { return new Random().nextInt(5) % 2 == 1; }
  boolean a26() { return Math.max(f, 0) % 2 == 1; }
  boolean a27(int i) { return (i & 0xff) % 2 == 1; }
  boolean a28(int i) { return (i | 1) % 2 == 1; }
  boolean a29(int i) { return (i * i) % 2 == 1; }
  boolean a30(int i) { return i % 10 % 2 == 1; }
  boolean a31(int i) { return -i % 2 == 1; }
  boolean a33() { int c = 0; for (String x : l) c++; return c % 2 == 1; }
  boolean a34() { int c = 0; for (String x : l) { if (c % 2 == 1) return true; c++; } return false; }
  boolean a35(int i) { return (i % 2) == (1); }
  boolean a36(int i) { return !(i % 2 == 1); }
  int a37(int i) { return i % 2 == 1 ? 3 : 4; }
  void a38(int i) { if (i % 2 == 1 && f > 2) f++; }
  void a39(int i) { do { i++; } while (i % 2 == 1); }
  void a40(int i) { System.out.println(i % 2 == 1); }
  boolean a41(Integer i) { return i % 2 == 1; }
  boolean a42(AbstractMap<?,?> i) { return i.size() % 2 == 1; }
  boolean a43(ArrayList<?> i) { return i.size() % 2 == 1; }
  boolean a44(int i) { return Math.abs(i % 2) == 1; }
  boolean a45(int i) { final int two = 2, one = 1; return i % two == one; }
  boolean a46(int i) { int two = 2, one = 1; return i % two == one; }
  boolean a47(int i) { i %= 2; return i == 1; }
  boolean a48(String i) { return Integer.parseInt(i) % 2 == 1; }
  boolean a49(Calendar i) { return i.get(3) % 2 == 1; }
  boolean a50(int i) { return i % 2
      == 1; }
  boolean a51(int i) { return i
      % 2 == 1; }
  boolean a52(int i) { return foo(
     i) % 2 == 1; }
  int foo(int k) { return f; }
  void a53(int i) { Runnable r = () -> { if (i % 2 == 1) f++; }; }
  boolean a54(int i) { return i % 2 == 1 || i % 2 != 1; }
  boolean a55(short i) { return i % 2 != 1; }
  boolean a56(int i) { return (i ^ 1) % 2 == 1; }
  boolean a57(int i, int j) { return (i & j) % 2 == 1; }
}
