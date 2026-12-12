import com.google.errorprone.annotations.Immutable;

// BUG: Diagnostic contains: 'V' is a mutable type variable
@Immutable(containerOf = "V")
class Test<V> extends X<V> {
  private final V t = null;
}
