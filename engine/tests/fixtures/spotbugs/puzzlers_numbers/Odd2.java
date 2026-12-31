import java.util.*;
import java.util.concurrent.*;
public class Odd2 {
  boolean s1(Collection<?> c) { return c.size() % 2 == 1; }
  boolean s2(Set<?> c) { return c.size() % 2 == 1; }
  boolean s3(LinkedList<?> c) { return c.size() % 2 == 1; }
  boolean s4(HashSet<?> c) { return c.size() % 2 == 1; }
  boolean s5(Deque<?> c) { return c.size() % 2 == 1; }
  boolean s6(Queue<?> c) { return c.size() % 2 == 1; }
  boolean s7(Vector<?> c) { return c.size() % 2 == 1; }
  boolean s8(HashMap<?,?> c) { return c.size() % 2 == 1; }
  boolean s9(TreeMap<?,?> c) { return c.size() % 2 == 1; }
  boolean t1(ConcurrentHashMap<?,?> c) { return c.size() % 2 == 1; }
  boolean t2(Mine c) { return c.size() % 2 == 1; }
  static class Mine { int size() { return 3; } int length() { return 3; } }
  static class My extends ArrayList<String> { boolean t3() { return size() % 2 == 1; } }
  boolean t4(My c) { return c.size() % 2 == 1; }
  boolean t5(AbstractList<?> c) { return c.size() % 2 == 1; }
  boolean t6(AbstractCollection<?> c) { return c.size() % 2 == 1; }
  boolean t7(SortedSet<?> c) { return c.size() % 2 == 1; }
  boolean t8(CharSequence c) { return c.length() % 2 == 1; }
  boolean t9(String c) { return c.length() % 2 == 1; }
  boolean u1(int i) { return i > 5 && i % 2 == 1; }
  boolean u2(int i) { return i >= 1 && i % 2 == 1; }
  boolean u3(int i) { return i > -1 && i % 2 == 1; }
  boolean u4(int i) { return 0 < i && i % 2 == 1; }
  boolean u5(int i, boolean q) { return i > 0 && q && i % 2 == 1; }
  boolean u6(int i) { return i <= 0 || i % 2 == 1; }
  boolean u7(int i) { if (i <= 0) return false; return i % 2 == 1; }
  boolean u8(int i) { if (i < 0) throw new RuntimeException(); return i % 2 == 1; }
  boolean u9(int i) { if (i > 0) { foo(); return i % 2 == 1; } return false; }
  boolean v1(int i) { while (i > 0) { if (i % 2 == 1) return true; i--; } return false; }
  boolean v2(int n) { for (int i = 0; i < n; i++) { if (i % 2 == 1) return true; } return false; }
  boolean v4(int i) { return i == 7 || i % 2 == 1; }
  boolean v5(int i) { return i < 0 ? false : i % 2 == 1; }
  boolean v6(int i) { return i >= 0 ? i % 2 == 1 : false; }
  int f; void set(int v) { f = v; }
  boolean v7() { return f >= 0 && f % 2 == 1; }
  boolean v8(int i) { return Math.abs(i) % 2 == 1; }
  boolean v9(int i) { int j = Math.abs(i); return j % 2 == 1; }
  boolean w1(int i) { int j = i & 7; return j % 2 == 1; }
  boolean w2(int i) { return (i & -8) % 2 == 1; }
  boolean w3(int i) { return (7 & i) % 2 == 1; }
  boolean w4(int i) { return (i & 7) / 2 % 2 == 1; }
  boolean w5(int i) { return (i & 7) + 1 % 2 == 1; }
  boolean w6(char c) { return (c - 'a') % 2 == 1; }
  boolean w7(char c) { int k = c; return k % 2 == 1; }
  boolean w8(int i) { return (i >>> 24) % 2 == 1; }
  boolean w9() { int k = 5; return k % 2 == 1; }
  boolean x1() { return 5 % 2 == 1; }
  boolean x2(int i) { return (char) i % 2 == 1; }
  boolean x3(int i) { return (byte) i % 2 == 1; }
  boolean x4(int i, boolean q) { int k = q ? 3 : i; return k % 2 == 1; }
  boolean x5(List<?> l, boolean q) { int k = q ? 3 : l.size(); return k % 2 == 1; }
  boolean x6(boolean[] l) { int k = l.length - 1; return k % 2 == 1; }
  boolean x7(int i) { return i % 2 == 1 && i % 2 == 1 && foo() % 2 == 1; }
  boolean x8(int i) { return i % 2 == 1
     && i % 2 == 1; }
  int foo() { return f; }
  boolean x9(int i) { assert i % 2 == 1; return true; }
  boolean y1(int[] a) { return a.length / 2 % 2 == 1; }
  boolean y2(int i) { return i % -2 == 1; }
  boolean y3(int i) { return i % 2 == 1 == true; }
  boolean y4(int i) { return i % 0x2 == 0x1; }
  boolean y5(Integer i) { return i.intValue() % 2 == 1; }
  boolean y6(int i) { return i % 2 == Integer.valueOf(1); }
  boolean y7(int i) { return (short) (i % 2) == 1; }
}
