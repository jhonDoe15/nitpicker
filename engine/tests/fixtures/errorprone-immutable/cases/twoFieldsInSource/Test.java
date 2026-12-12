import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains: arrays are mutable
  final int[] xs = {1};
  // BUG: Diagnostic contains: arrays are mutable
  final int[] ys = {1};
}
