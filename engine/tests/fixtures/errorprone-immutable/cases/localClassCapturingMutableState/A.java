import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;
import java.util.List;

@Immutable
class A {
  @Immutable
  interface B {
    int get();
  }

  void test() {
    List<Integer> xs = new ArrayList<>();
    @Immutable
    // BUG: Diagnostic contains: This anonymous class implements @Immutable interface 'B', but
    // closes over 'xs', which is not @Immutable because 'List' is mutable
    class C implements B {
      @Override
      public int get() {
        return xs.get(0);
      }
    }
  }
}
