import com.google.errorprone.annotations.Immutable;
import java.util.ArrayList;

abstract class Test {
  @Immutable
  interface ImmutableProvider {
    Object get();
  }

  void test(ImmutableProvider f) {
    test(ArrayList::new);
  }
}
