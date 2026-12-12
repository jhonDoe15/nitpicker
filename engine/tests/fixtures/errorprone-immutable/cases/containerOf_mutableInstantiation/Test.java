import com.google.errorprone.annotations.Immutable;

@Immutable
class Test<T> {
  // BUG: Diagnostic contains:
  // 'X' was instantiated with mutable type for 'V'
  // 'T' is a mutable type variable
  private final X<T> t = null;
}
