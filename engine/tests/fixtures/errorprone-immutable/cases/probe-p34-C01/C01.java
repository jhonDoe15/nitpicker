import com.google.errorprone.annotations.*;
import java.util.*;
import java.util.function.*;
public class C01 {
  @Immutable interface F { int get(); }
  static class Gx<T> { T t; }
  static <T> Gx<T> mk(T t) { return null; }
  static <T> Optional<T> opt(T t) { return null; }
  static Optional<String> os() { return null; }
  enum E { A }
  record Rc(int x) { }
  <T extends Number> T num() { return null; }
  void m(List<String> items, boolean b) { var x = b ? 1 : "a"; F f = () -> x.hashCode(); }
}
