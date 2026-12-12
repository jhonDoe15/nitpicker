import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
public class X<T> {
  final T xs = null;
}
