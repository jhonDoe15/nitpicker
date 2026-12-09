import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "V")
class Test<V> {
  private final X<V> t = null;
}
