package p;
import java.util.*;
import org.jspecify.annotations.Nullable;
public class A {
  @Nullable List<String> fl;
  static @Nullable List<String> sl;
  @Nullable String[] arr;
  @Nullable List<String> get() { return null; }
  void a(@Nullable List<String> l) { for (String s : l) {} l.size(); }
  void b() { for (String s : fl) {} fl.size(); }
  void c() { for (String s : sl) {} sl.size(); }
  void d() { for (String s : this.fl) {} fl.size(); this.fl.size(); }
  void e() { for (String s : get()) {} get().size(); }
  void f(@Nullable List<String> l) { for (String s : (l)) {} l.size(); }
  void g(@Nullable List<String> l) { l.size(); for (String s : l) {} }
  void h(@Nullable String[] x) { for (String s : x) {} int n = x.length; }
  void i(@Nullable List<String> l) { for (String s : l) { l = null; } l.size(); }
  void j(@Nullable List<String> l) { for (String s : l) { break; } l.size(); }
  void k(@Nullable List<String> l, @Nullable List<String> m) { for (String s : (l != null ? l : m)) {} l.size(); }
  void l(@Nullable List<String> l, boolean z) { if (z) { for (String s : l) {} } l.size(); }
  void m(@Nullable List<String> l) { while (true) { for (String s : l) {} break; } l.size(); }
  void n(@Nullable List<String> l) { for (String s : l) { return; } l.size(); }
  void o(@Nullable List<String> l) { for (String s : l) { throw new RuntimeException(); } }
  void p(@Nullable List<String> l) { for (String s : l) { foo(); } l.size(); }
  void q(@Nullable List<String> l) { for (String s : l) { for (String t : l) {} } l.size(); }
  void foo() {}
  void r(@Nullable List<String> l) { for (var s : l) {} l.size(); }
  void s(@Nullable List<String> l) { Runnable r = () -> { for (String s : l) {} l.size(); }; }
  void t() { for (String s : fl) { fl = null; } fl.size(); }
  void u() { for (String s : fl) { foo(); } fl.size(); }
  void v(A a) { for (String s : a.fl) { } a.fl.size(); }
  void w(Map<String, @Nullable List<String>> m) { for (String s : m.get("a")) { } m.get("a").size(); }
}
