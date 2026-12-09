import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable
class Test {
  // BUG: Diagnostic contains: is not annotated
  final X<String> x = null;
}
