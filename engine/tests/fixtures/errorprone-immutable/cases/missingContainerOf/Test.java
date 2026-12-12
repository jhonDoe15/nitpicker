import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
class Test<T> {
  // BUG: Diagnostic contains: 'T' is a mutable type variable
  private final T t = null;
}
