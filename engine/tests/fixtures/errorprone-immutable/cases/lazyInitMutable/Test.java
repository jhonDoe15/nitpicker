import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.concurrent.LazyInit;
import java.util.List;

@Immutable
class Test {
  // BUG: Diagnostic contains: 'List' is mutable
  @LazyInit List<Integer> a = null;
}
