import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains: not annotated
  final Holder<Object> h = null;
}
