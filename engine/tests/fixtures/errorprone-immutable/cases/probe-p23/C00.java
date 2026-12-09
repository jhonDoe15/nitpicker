import com.google.errorprone.annotations.*;
import java.util.*;
import java.util.function.*;
public class C00 {
  @Immutable interface F { int get(); }
  static class P { int pm() { return 1; } static int sp() { return 1; } }
  interface WithDefault { default int dm() { return 1; } }
  class Outer2 extends P implements WithDefault {
    void m() {
      F a = () -> pm();
      F b = () -> dm();
      F c = () -> sp();
      F d = new F() { public int get() { return pm(); } };
      F e = new F() { public int get() { return dm() + hashCode(); } };
      F f = new F() { public int get() { return get2(); } int get2() { return 1; } };
      F g = new F() { public int get() { return outerOnly(); } };
      F h = () -> { F i = () -> pm(); return i.get(); };
      F j = new F() { public int get() { F k = () -> pm(); return k.get(); } };
      F l = new F() { public int get() { F k = () -> get(); return k.get(); } };
      F n = new F() { public int get() { F k = () -> this.get(); return k.get(); } };
      F o = () -> toString().length();
      F p = () -> Outer2.this.pm();
      F q = () -> Outer2.super.pm();
      F r = () -> C00.this.outerOnly();
      F s = () -> outerOnly();
    }
  }
  int outerOnly() { return 1; }
  @Immutable static class ImmOuter { int ok() { return 1; } 
    void m() { F a = () -> ok(); F b = new F() { public int get() { return ok(); } }; class L implements F { public int get() { return ok(); } } } }
  <T> T gen(T t) { return t; }
  void m2() { F a = () -> gen(1); F b = () -> this.<Integer>gen(1); F c = () -> C00.this.<Integer>gen(1); }
}
