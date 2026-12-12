import com.google.errorprone.annotations.Immutable;
import java.util.*;
import java.util.function.*;
public class C07 {
  @Immutable interface F { int get(); }
  @Immutable interface H extends F { }
  interface Plain extends F { }
  <T extends F> void gen(T t) {}
  void take(F f) {}
  void take2(Function<String, F> f) {}
  void take3(F... f) {}
  boolean b() { return true; }
  F ret(List<String> items) { return () -> items.size(); }
  void m(List<String> items, boolean b) {
    Object o = (F & java.io.Serializable) () -> items.size();
  }
}
