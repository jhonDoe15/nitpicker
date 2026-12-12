import com.google.errorprone.annotations.Immutable;
import java.util.Map;

@Immutable
class Test {
  // BUG: Diagnostic contains:
  final Map<String, String> a = null;
}
