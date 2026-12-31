import java.util.*;
public class Avg { int f, g; void set(int v) { f = v; g = v; }
  interface Sub extends Comparable<Sub> { } interface Own { int compareTo(Own o); int compare(Own a, Own b); }
  boolean c1(Sub a, Sub b) { return a.compareTo(b) == 1; }
  boolean c2(Own a, Own b) { return a.compareTo(b) == 1; }
  boolean c3(Own a, Own b) { return a.compare(b, b) == 1; }
  interface SubC extends Comparator<String> { }
  boolean c4(SubC a) { return a.compare("", "") == 1; }
  boolean c5(java.time.chrono.ChronoLocalDate a) { return a.compareTo(a) == 1; }
  boolean c6(Comparator<String> a) { return a.compare("", "") > 1; }
  boolean c7(Comparator<String> a) { return a.compare("", "") == 0; }
  boolean c8(Comparator<String> a, int k) { return a.compare("", "") == k; }
  boolean c9(Comparator<String> a, boolean q) { int r = 0; if (q) r = a.compare("", ""); return r == 1; }
  boolean d1(Comparator<String> a, boolean q) { int r = 0; r = a.compare("", ""); if (r == 1) return true; return r == -1; }
  boolean d2(Comparator<String> a) { return a.compare("", "")
     == 1; }
  boolean d3(Comparator<String> a) { return a
     .compare("", "") == 1
     ; }
  boolean d4(Comparator<String> a) { return a.compare("", "") == 1 || a.compare("", "") == 1; }
  int e1(Comparator<String> a) { return -a.compare("", "") - a.compare("", ""); }
  int e2(Comparator<String> a) { return -a.compare("", "") + -a.compare("", ""); }
  int e3(boolean q, Comparator<String> a) { return q
     ? a.compare("", "")
     : -a.compare("", ""); }
  int e4(Comparator<String> a) { int r = a.compare("", "");
    foo();
    return -r; }
  int foo() { return f; }
  int x1(int[] x, int a, int b) { return x[(a + b) / 2]
    + x[(a + b) / 2]; }
  int x2(int[] x, int a, int b) { int m = (a + b) / 2;
    foo();
    return x[m]; }
  int x3(int[] x, int a, int b) { int m = (a + b) / 2;
    foo(); x[m] = 3;
    return x[m]; }
  int x4(int[] x, int a) { return x[(a + 3) / 2]; }
  int x5(int[] x, int a) { return x[(3 + a) / 2]; }
  int x6(int[] x, int a) { return x[(a + x.length) / 2]; }
  int x7(int[] x, int a) { return x[(a + a * 3) / 2]; }
  int x8(int[] x, byte a, int b) { return x[(a + b) / 2]; }
  int x9(int[] x, char a, char b) { return x[(a + b) / 2]; }
  int y1(int[] x, List<?> a, List<?> b) { return x[(a.size() + b.size()) / 2]; }
  int y2(int[] x, int a, int b) { return x[(int) ((a + b) / 2)]; }
  int y3(int[] x, int a, int b) { int m = (a + b) / 2; m = m; return x[m]; }
  int y4(int[] x, int a, int b, boolean q) { int m = 0; if (q) m = (a + b) / 2; return x[m]; }
  int y5(int[] x, int a, int b, boolean q) { int m; if (q) m = (a + b) / 2; else m = (a - b); return x[m]; }
  int y6(int[] x, int a, int b) { int lo = 0, hi = x.length; while (lo < hi) { int m = (lo + hi) / 2; if (x[m] < a) lo = m; else hi = m - 1; } return 0; }
  int y7(int[] x, int a, int b) { return x[(a + b) / 2] = 1; }
  int y8(int[] x, int a, int b) { return x[(a + b) / 2]++; }
  Object y9(Object[] x, int a, int b) { return x[(a + b) / 2]; }
  Object z1(byte[] x, long a, long b) { return x[(int) ((a + b) / 2)]; }
  Object z2(byte[] x, int a, int b) { int s = a + b; int m = s >> 1; return x[m]; }
  Object z3(byte[] x, int a, int b) { int s = 0; s += a; s += b; return x[s / 2]; }
  Object z4(byte[] x, int a, int b) { x[(a + b) / 2] += 3; return x[f + g >> 1]; }
  Object z5(byte[] x, int a, int b) { return x[a + (b - a) / 2]; }
  Object z6(byte[] x, int a, int b) { return x[-(a + b) / 2]; }
  Object z7(byte[] x, int a, int b) { return x[(a + b + 1) / 2]; }
  Object z8(byte[] x, int a, int b) { return x[(a + b - 1) / 2]; }
  Object z9(byte[] x, int a, int b) { return x[(1 + a + b) / 2]; }
}
