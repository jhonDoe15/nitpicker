import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "V")
class X<V> {
  private final V t = null;
}
