package calls;
import java.util.*;
class V implements Comparable<Object> { public int compareTo(Object o) { return 1; } static boolean eqs(Object a, Object b) { return true; } static boolean reflectionEquals(Object a, Object b, Collection<String> c) { return true; } static boolean equals3(Object a, Object b, Object c) { return true; } static boolean equalsI(Object a, int b) { return true; } static boolean equalsS(Object a, String... b) { return true; } static boolean equalsN() { return true; } static boolean equalsSS(String a, String b) { return true; } boolean equalsII(Object a, Collection<String> c) { return true; } }
class M {
  Comparable<Object> c; V v; V2 v2; other.O o;
  int n1() { return -v.compareTo(o); }
  int n2() { return -o.compareTo(o); }
  int n3() { return -c.compareTo(o); }
  boolean s1() { return v.compareTo(o) == 1; }
  boolean s2() { return v2.compareTo(o) == 1; }
  boolean s3() { return o.compareTo(o) == 1; }
  boolean s4() { return c.compareTo(o) == 1; }
  static class V2 implements Comparable<Object> { public int compareTo(Object o) { return 1; } }
}
class E1 { V v; public boolean equals(Object o) { return V.reflectionEquals(this, o, Collections.<String>emptyList()); } }
class E2 { V v; public boolean equals(Object o) { return V.equals3(this, o, v); } }
class E3 { V v; public boolean equals(Object o) { return V.equalsI(o, 1); } }
class E4 { V v; public boolean equals(Object o) { return V.equalsS(o); } }
class E5 { V v; public boolean equals(Object o) { return V.equalsN(); } }
class E6 { V v; public boolean equals(Object o) { return V.equalsSS("", ""); } }
class E7 { V v; public boolean equals(Object o) { return new V().equalsII(o, null); } }
class E8 { V v; public boolean equals(Object o) { return V.reflectionEquals(o, v, Collections.<String>emptyList()); } }
class E9 { V v; public boolean equals(Object o) { return v == null && V.equals3(v, o, v); } }
class S1 { int f(int a, int b, int x) { return a << (24 + (x & 7)); } int g(int a, int x) { return a << 24 + (x & 7); }  int h(int a, int x) { return a << 16 + (x & 7); } int i(int a, int x) { return a << 7 + (x & 7); } int j(int a, int x) { return a << 24 + x; } }
