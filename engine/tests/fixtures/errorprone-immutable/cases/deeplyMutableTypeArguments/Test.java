import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;
import java.util.Map;

@Immutable
class Test {
  // BUG: Diagnostic contains: instantiated with mutable type for 'E'
  final ImmutableList<ImmutableList<ImmutableList<Map<String, String>>>> l = null;
}
