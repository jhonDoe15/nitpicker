import com.google.common.collect.ImmutableList;
import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains:
  final ImmutableList l = null;
}
