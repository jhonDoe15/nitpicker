import com.google.errorprone.annotations.*;
import java.util.*;
import java.util.function.*;
public class C00 {
  @Immutable interface F { int get(); }
  void m(List<String> items) {
    F a = new F() { public int get() { return later; } int later; };
    F b = new F() { public int get() { return later2; } final int later2 = 1; };
    F c = new F() { public int get() { return h(); } int h() { return 1; } };
    F d = new F() { final int x = 1; int y = x + 1; public int get() { return y; } };
    F e = new F() { int y = 1; public int get() { return 1; } int z = y; };
    var o = new Object() { int x; };
    F f = () -> o.x;
    int arr[] = new int[1];
    F g = () -> arr[0];
    F h = new F() { public int get() { class In { int q; } return new In().q; } };
    F i = new F() { public int get() { Runnable r = () -> items.size(); return 1; } };
    F j = new F() { public int get() { F k = () -> items.size(); return 1; } };
  }
}
