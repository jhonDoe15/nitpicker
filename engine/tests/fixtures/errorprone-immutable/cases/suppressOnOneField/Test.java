import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  @SuppressWarnings("Immutable")
  final int[] xs = {1};

  // BUG: Diagnostic contains: arrays are mutable
  final int[] ys = {1};
}
