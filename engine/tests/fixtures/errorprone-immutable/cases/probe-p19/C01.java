import com.google.errorprone.annotations.*;
import java.util.*;
public class C01 {
  @Immutable interface F { int get(); }
  enum E implements F {
    A { public int get() { return mm.size(); } },
    B { int k; public int get() { return k; } },
    C { public int get() { return 1; } };
    List<String> mm = null;
  }
  enum E2 implements F { X; int cnt; public int get() { return cnt; } }
  enum E3 implements F { X; final int cnt = 1; public int get() { return cnt; } }
  enum E4 { X { int z; }, Y; int w; }
  interface I2 extends F { }
  static final F CONST = new F() { int a; public int get() { return a; } };
  static F make(final List<String> l) { return new F() { public int get() { return l.size(); } }; }
}
