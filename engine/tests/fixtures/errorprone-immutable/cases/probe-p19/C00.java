import com.google.errorprone.annotations.*;
import java.util.*;
import java.util.function.*;
public class C00 {
  @Immutable interface F<T> { T get(); }
  @Immutable(containerOf = "T") static abstract class Cont<T> { abstract T get(); }
  static abstract class Mid<A, B> extends Cont<B> implements F<B> { }
  static class Plain implements F<String> { public String get() { return ""; } }
  static class Plain2<T> implements F<List<T>> { public List<T> get() { return null; } }
  static abstract class Ab { Ab(int x) {} }
  @Immutable static abstract class AbI { AbI(int x) {} int cnt; }
  static class Mut { int q; }
  void m(List<String> items, Mut mu) {
    Plain a = new Plain() { int n; };
    Plain2<String> b = new Plain2<String>() { int n; };
    Plain2<Mut> c = new Plain2<Mut>() { final Mut n = null; };
    Cont<Mut> d = new Cont<Mut>() { Mut get() { return mu; } };
    Cont<String> e = new Cont<String>() { String get() { return ""; } final Mut x = mu; };
    Mid<String, Integer> f = new Mid<String, Integer>() { public Integer get() { return 1; } };
    Mid<Mut, Mut> g = new Mid<Mut, Mut>() { final Mut m = null; public Mut get() { return null; } };
    AbI h = new AbI(items.size()) { };
    Ab i = new Ab(items.size()) { };
    Cont<List<String>> j = new Cont<>() { List<String> get() { return items; } };
    Cont<Mut> k = new Cont<>() { final Mut z = null; Mut get() { return null; } };
    F<String> l = new F<>() { public String get() { return items.get(0); } };
    F<Mut> m = new F<>() { final Mut z = null; public Mut get() { return null; } };
  }
}
