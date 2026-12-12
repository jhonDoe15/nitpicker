import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains: 'I' is not annotated with
  // @com.google.errorprone.annotations.Immutable
  private final I i = new I() {};
}
