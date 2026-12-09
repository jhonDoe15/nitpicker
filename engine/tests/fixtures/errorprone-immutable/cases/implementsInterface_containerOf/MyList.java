import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "T")
public interface MyList<T> {
  T get(int i);
}
