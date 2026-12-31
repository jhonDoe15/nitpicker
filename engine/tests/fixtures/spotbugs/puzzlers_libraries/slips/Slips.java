package slips;

import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;

class Slips {
  int last(int i) { return i = i++; }
  Integer boxed(Integer i) { i = i++; return i; }
  int plain(int i) { i = i++; return i; }
  int loop(int n) { int i = 0; for (; i < n; i = i++) { n--; } return i; }
  Date stamp(java.sql.Timestamp d) { d.setMonth(12); return d; }
  Date date(Date d) { d.setMonth(12); return d; }
  Calendar gregorian(GregorianCalendar c) { c.set(2020, 12, 1); return c; }
  Calendar plain(Calendar c) { c.set(2020, 12, 1); return c; }
  Calendar extended() { return new GregorianCalendar(2020, 12, 1) { }; }
  Calendar made() { return new GregorianCalendar(2020, 12, 1); }
  boolean cast(int x) { return (int) (x % 2) == 1; }
  boolean character(int x) { return x % 2 == '\1'; }
  long wide(String a, Slips b) { long r = compareTo(b); return -r; }
  double real(Slips b) { double r = compareTo(b); return -r; }
  long direct(Slips b) { return -compareTo(b); }
  int compareTo(Slips b) { return 1; }
  void both(int x) { try { if (x < 0) { last(1); return; } last(2); } finally { if (x % 2 == 1) last(3); } }
  static class Same { Object v; static boolean same(Object a, Object b) { return true; } public boolean equals(Object o) { return same((Object) this, o); } }
  static class Arrayed { Object v; public boolean equals(Object o) { return java.util.Arrays.equals(new Object[] {v}, new Object[] {o}); } }
}
