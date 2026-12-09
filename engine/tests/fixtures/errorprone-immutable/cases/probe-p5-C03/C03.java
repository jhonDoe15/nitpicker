import com.google.errorprone.annotations.Immutable;
import java.util.*;
import java.util.function.*;
public class C03 {
  @Immutable interface F { int get(); }
  enum E { A { int x() { return 1; } }, B; int x() { return 0; }
    List<String> mm = null;
    F f = () -> mm.size(); }
  @Immutable interface Fn<T,R> { R apply(T t); }
  List<String> items = new ArrayList<>();
  void m(String s) {
    Fn<String,Integer> f1 = x -> x.length() + items.size();
    Fn<String,Integer> f2 = String::length;
    Fn<String,Integer> f3 = items::indexOf;
    Fn<List<String>,Integer> f4 = List::size;
    Fn<Object,Integer> f5 = Object::hashCode;
    Fn<String,Object> f6 = this::foo;
    Fn<String,Object> f7 = C03::bar;
    Fn<int[],Object> f8 = int[]::clone;
    Fn<Integer,int[]> f9 = int[]::new;
    Fn<String,Object> f10 = StringBuilder::new;
    Fn<Integer,Object> f11 = ArrayList::new;
    Fn<String,Object> f12 = new C03()::foo;
    Fn<String,Object> f13 = s::concat;
    Fn<String,Object> f14 = "lit"::concat;
    Fn<String,Object> f16 = Objects::requireNonNull;
  }
  Object foo(String x) { return x; }
  static Object bar(String x) { return x; }
}
