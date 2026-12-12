import com.google.errorprone.annotations.*;
import java.util.*;
import java.util.function.*;
public class C00 {
  @Immutable interface F { int get(); }
  void m() {
    F a = () -> { Comparator<? super String> c = null; return 1; };
    F b = new F() { public int get() { Consumer<? super String> c = null; return 1; } };
    F c = new F() { public int get() { return take(null); } int take(List<? super Integer> l) { return 1; } };
  }
}
