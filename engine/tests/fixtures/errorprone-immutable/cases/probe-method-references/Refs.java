import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.ImmutableTypeParameter;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Supplier;

class Refs {
  @Immutable
  interface Fn {
    int f();
  }

  @Immutable
  interface Op<A> {
    A apply(A a);
  }

  interface Box<@ImmutableTypeParameter E> {
    E get();
  }

  final List<String> names = new ArrayList<>();
  final String label = "x";
  int size() { return 0; }

  static class Sub extends Refs {
    void s() {
      Fn a = super::size;
    }
  }

  List<String> make() { return null; }
  List<String> boxed() { return null; }

  void m(List<String> list, String s, int[] ints) {
    Fn a = list::size;
    Fn b = s::length;
    Fn c = this::size;
    Fn d = names::size;
    Fn e = label::length;
    Fn f = make()::size;
    Fn g = new ArrayList<String>()::size;
    Op<String> h = String::trim;
    Op<String> i = s::concat;
    Box<List<String>> j = () -> list;
    Box<String> k = () -> s;
    Box<List<String>> l = this::boxed;
    Supplier<Object> n = ints::clone;
    Fn o = ints::hashCode;
    Box<StringBuilder> p = StringBuilder::new;
  }
}
