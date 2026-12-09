import com.google.errorprone.annotations.Immutable;

enum Test {
  ;
  // BUG: Diagnostic contains: @Immutable class has mutable field
  private final Object o = null;
}
