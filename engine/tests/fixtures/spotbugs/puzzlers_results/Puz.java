import java.util.*;
public class Puz { int f; byte g; void set(int v) { f = v; g = (byte) v; } int foo() { return f; }
  int b01(int i) { i = i++; return i; }
  int b02(int i) { i = i++ + 1; return i; }
  int b03(int i) { int j = i++; return j; }
  int b04(int i) { return i++; }
  int b05(int i) { i = i--; return i; }
  void b06(int i) { while (i < 3) { i = i++; } }
  Date c01() { return new Date(2020, 12, 1); }
  Date c02() { return new Date(2020, 11, 1); }
  Date c03() { return new Date(2020, -1, 1); }
  Calendar c04() { return new GregorianCalendar(2020, 12, 1); }
  void c05(Calendar c) { c.set(2020, 12, 1); }
  void c06(Calendar c) { c.set(Calendar.MONTH, 12); }
  void c07(Date c) { c.setMonth(12); }
  void c08(java.sql.Date c) { new java.sql.Date(1, 12, 1); }
  int c09(int m) { m = 12; return new Date(2020, m, 1).getDay(); }
  void foo(long k) { f = (int) k; }
}
class ItEnt<K, V> implements Iterator<Map.Entry<K, V>>, Map.Entry<K, V> { int n; public boolean hasNext() { return n++ < 3; } public Map.Entry<K, V> next() { return this; } public K getKey() { return null; } public V getValue() { return null; } public V setValue(V v) { return null; } }
