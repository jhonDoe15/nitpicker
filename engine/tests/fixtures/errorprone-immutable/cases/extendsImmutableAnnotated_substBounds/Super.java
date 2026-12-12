import com.google.errorprone.annotations.Immutable;
import java.util.List;

@Immutable(containerOf = {"A"})
public class Super<A, B> extends SuperMost<A> {
  public final int x = 42;
}
