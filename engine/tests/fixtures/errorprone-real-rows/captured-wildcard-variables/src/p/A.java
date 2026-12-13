package p;
import java.util.function.*;
public class A {
  static class Two<A,B> { void takeB(Function<B,B> f){} void takeA(Function<A,A> f){} <X> void own(Function<X,X> f){} void both(Function<A,B> f){} }
  void a(Two<?,String> t, Function<String,String> g){ t.takeB(g::apply); }
  void c(Two<?,String> t, Function<String,String> g){ t.own(g::apply); }
  void d(Two<String,?> t, Function<String,String> g){ t.takeA(g::apply); }
  void e(Two<String,String> t, Function<String,String> g){ t.takeA(g::apply); }
  Two<?,String> fld;
  void f(Function<String,String> g){ fld.takeB(g::apply); this.fld.takeB(g::apply); }
  void g(Function<String,String> g){ Two<?,String> loc = null; loc.takeB(g::apply); }
  void h(Function<String,String> g){ Two<? extends Object,String> loc = null; loc.takeB((g::apply)); }
  void i(Function<String,String> g){ Two<?,String> loc = null; loc.takeB(g::apply); }
}
