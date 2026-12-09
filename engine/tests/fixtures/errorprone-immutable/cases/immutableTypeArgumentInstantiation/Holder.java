import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
public class Holder<T> {
  public final T t = null;
}
