import com.google.errorprone.annotations.*;
import java.util.*;
import java.util.function.*;
public class C05 {
  @Immutable interface F { int get(); }
  static class Gx<T> { T t; }
  static <T> Gx<T> mk(T t) { return null; }
  static <T> Optional<T> opt(T t) { return null; }
  static Optional<String> os() { return null; }
  enum E { A }
  record Rc(int x) { }
  void m(List<String> items) { var x = new Gx<String>(){ }; F f = () -> x.hashCode(); }
}
