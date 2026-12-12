import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = {"A"})
public class SuperMost<A> {
  public final A x = null;
}
