package p;

import java.util.*;
class Parens {
  List raw; boolean b; List<String> ok;
  List<String> a() { return
    (
    b ? raw : null); }
  List<String> c() { return
    (
    b ?
    (raw) : null); }
  List<String> d(int i) { return
    (
    switch (i) { case 1 ->
      raw; default -> null; }); }
  void e() { List<String> v; v =
    (raw); v = (
    v = raw); }
  List<String>[] f(List[] r) { return
    (r); }
  java.util.function.Supplier<List<String>> g() { return
    (
    () -> raw); }
  List<String> h(int i) { List<String> v = switch (i) { case 1:
      yield
      raw;
    default: yield null; }; return v; }
  void i(int i) { switch (i) { case 1 -> raw.clear(); case 2 -> b = raw.isEmpty(); default -> {} } }
  List<String> j() { List<String> v = (List<String>) (raw); return v; }
  void k() { for (List<String> x :
    (
    (List<List>) null)) {} }
}
