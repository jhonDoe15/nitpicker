import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "N")
public class SuperMostType<N> {
  public final N f = null;
}
