package kinds;
import java.util.*;
class A1 { public boolean equals(Object o) { return org.apache.commons.lang.builder.EqualsBuilder.reflectionEquals(this, o, Collections.<String>emptyList()); } }
class A2 { public boolean equals(Object o) { return org.shaded.apache.commons.lang3.builder.EqualsBuilder.reflectionEquals(this, o, Collections.<String>emptyList()); } }
class A3 { public boolean equals(Object o) { return org.apache.commons.lang3.builder.EqualsBuilder.of() == o; } }
class A4 { public boolean equals(Object o) { return org.apache.commons.lang3.builder.EqualsBuilder.two(o) == 1; } }
class A5 { public boolean equals(Object o) { return new org.apache.commons.lang3.builder.EqualsBuilder() == null; } }
class A6 { public boolean equals(Object o) { org.apache.commons.lang3.builder.EqualsBuilder b = null; return b.toString().length() == 1; } }
class K { interface J { int compareTo(Object a); } interface J2 extends Comparable<Object> {} interface G<T> { int compareTo(T a); int compare(T a, T b); } interface G2 { int compare(String a, String b); }
 static abstract class AA implements Comparable<Object> {} static class AB extends AA { public int compareTo(Object a) { return 1; } }
 static class CC implements Comparator<String> { public int compare(String a, String b) { return 1; } }
 boolean a(J j, Object o) { return j.compareTo(o) == 1; }
 boolean b(J2 j, Object o) { return j.compareTo(o) == 1; }
 boolean c(G<String> j, String o) { return j.compareTo(o) == 1; }
 boolean d(G<String> j, String o) { return j.compare(o, o) == 1; }
 boolean e(G2 j, String o) { return j.compare(o, o) == 1; }
 boolean f(AA j, String o) { return j.compareTo(o) == 1; }
 boolean g(AB j, String o) { return j.compareTo(o) == 1; }
 boolean h(CC j, String o) { return j.compare(o, o) == 1; }
 boolean i(java.text.Collator j, Object o) { return j.compare(o, o) == 1; }
 boolean k(java.text.RuleBasedCollator j, Object o) { return j.compare(o, o) == 1; }
 <T extends AB> boolean l(T j, Object o) { return j.compareTo(o) == 1; }
 enum E1 { A; boolean m(E1 o) { return this.compareTo(o) == 1; } }
 class M implements Comparable<Object> { public int compareTo(Object o) { return 1; } boolean n(Object o) { return compareTo(o) == 1; } boolean p(Object o) { return super.hashCode() == 1; } }
 class M2 extends M { boolean n(Object o) { return super.compareTo(o) == 1; } boolean q(Object o) { return compareTo(o) == 2; } }
}
class S {
 int a(int a, int x) { return a << 31 + (x & 7); }
 int b(int a, int x) { return a << 32 + x; }
 long c(long a, int x) { return a << 32 + (x & 7); }
 long d(long a, int x) { return a << 40 + (x & 7); }
 long e(long a, int x) { return a << 63 + (x & 7); }
 int f(int a, int x) { return a << -100 + (x & 7); }
 int g(int a, int x) { a <<= 24 + (x & 7); return a; }
 int h(int a, long x) { return a << 24 + (x & 7); }
 int i(int a, int x) { return a << 24 + (7 & x); }
 int j(int a, int x) { return a << 24 + (x & x); }
 int k(int a, int x) { int y = 24; return a << y + (x & 7); }
 static final int Y = 24; int l(int a, int x) { return a << Y + (x & 7); }
 int m(int a, int x) { return a << 24 + (x & 7) + 1; }
 int n(int a, int x) { return a << 8 + (x & 7) + 1; }
 int o(int a, int x) { return a << 8 + x + 1; }
}
class L { static Object k, c, d; static java.util.logging.Logger log; boolean q; static boolean z;
  static void a() { if (z || c != null) return;
    c = new Object(); log.info("" + c); }
  static void b() { if (c != null || z) return;
    c = new Object(); log.info("" + c); }
  static void c() { if (z && c == null) {
    c = new Object(); log.info("" + c); } }
  static void d() { if (c == null && z) {
    c = new Object(); log.info("" + c); } }
  static void e() { if (c == null || z) {
    c = new Object(); log.info("" + c); } }
  static void f() { if (z || c == null) {
    c = new Object(); log.info("" + c); } }
  static void g() { if (d == null || c != null) return;
    c = new Object(); }
  static void h() { if (d == null && c == null) {
    c = new Object(); } }
  static void i() { if (d == null || c != null) return;
    d = new Object(); }
  static void j() { if (d == null || c == null) {
    c = new Object(); d = new Object(); } }
  static void k() { if (d == null || c == null) {
    d = new Object(); c = new Object(); } }
  static void l() { if (d != null || c != null || k != null) return;
    k = new Object(); }
  static void m() { if (d != null || c != null || k != null) return;
    d = new Object(); }
  static void n() { if (d == null) return; if (c != null) return;
    c = new Object(); }
  static void o() { if (d == null) { a(); return; } if (c != null) return;
    c = new Object(); }
  static void p() { if (d == null) a(); if (c != null) return;
    c = new Object(); }
}
