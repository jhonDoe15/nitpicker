import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains:
  final X<Object> x = null;
}
