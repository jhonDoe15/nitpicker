import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.concurrent.LazyInit;
import java.util.ArrayList;
import java.util.List;

class Caps<T> {
  @Immutable
  interface Fn {
    int f();
  }

  @Immutable
  interface GFn<X> {
    X get();
  }

  int counter;
  final List<String> names = new ArrayList<>();
  final String label = "x";
  @LazyInit int lazy;
  @SuppressWarnings("Immutable") int quiet;
  static int shared;
  final T held = null;

  int helper() {
    return 1;
  }

  static int util() {
    return 2;
  }

  void m(T param, List<String> list, final int n) {
    String s = "a";
    List<Integer> local = new ArrayList<>();
    var inferred = new ArrayList<String>();
    int[] arr = new int[1];
    Fn a = () -> counter;
    Fn b = () -> names.size();
    Fn c = () -> label.length();
    Fn d = () -> lazy;
    Fn e = () -> quiet;
    Fn f = () -> shared;
    Fn g = () -> s.length();
    Fn h = () -> local.size();
    Fn i = () -> inferred.size();
    Fn j = () -> arr[0];
    Fn k = () -> n;
    Fn l = () -> list.size();
    Fn o = () -> param.hashCode();
    Fn p = () -> helper();
    Fn q = () -> util();
    Fn r = () -> this.counter;
    Fn t = () -> this.helper();
    Fn u = () -> this.hashCode();
    Fn v = () -> held.hashCode();
    Fn w = () -> { int x = 3; return x + helper() + toString().length(); };
    Fn y = () -> { Fn z = () -> counter; return 0; };
    Fn aa = () -> System.identityHashCode(this);
    Fn bb = new Fn() {
      public int f() {
        return counter + later + own();
      }
      int own() { return 0; }
      int later = 5;
    };
    Fn cc = new Fn() {
      int mine = 1;
      public int f() {
        return mine + super.hashCode();
      }
    };
    GFn<List<String>> dd = () -> list;
    GFn<String> ee = () -> s;
    for (String each : list) {
      Fn ff = () -> each.length();
    }
    class Local implements Fn {
      public int f() {
        return s.length() + counter;
      }
    }
  }

  class Inner {
    int innerField;
    void k() {
      Fn a = () -> innerField + counter;
      Fn b = () -> Caps.this.counter;
      Fn c = () -> helper();
    }
  }
}
