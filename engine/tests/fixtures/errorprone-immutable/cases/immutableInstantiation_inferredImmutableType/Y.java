import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
public class Y<T> {
  final X<? extends T> xs = null;
}
