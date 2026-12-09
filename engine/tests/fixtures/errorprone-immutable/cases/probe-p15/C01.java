import com.google.errorprone.annotations.*;
import java.util.*;
public class C01 {
  @Immutable interface F { int get(); }
  @Immutable static class Base { }
  void m() {
    class L extends Base { void f(List<? super Integer> l) { } }
    Base b = new Base() { void f(List<? super Integer> l) { } };
  }
}
