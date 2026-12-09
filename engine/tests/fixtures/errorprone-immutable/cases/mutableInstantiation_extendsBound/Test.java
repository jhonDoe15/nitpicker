import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
class Test {
  // BUG: Diagnostic contains: instantiated with mutable type
  final X<Object> x = null;
}
