import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains: instantiated
  final X<?> x = null;
}
