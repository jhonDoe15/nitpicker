import com.google.errorprone.annotations.Immutable;

@Immutable
class Test {
  // BUG: Diagnostic contains: non-final
  int a = 42;
}
