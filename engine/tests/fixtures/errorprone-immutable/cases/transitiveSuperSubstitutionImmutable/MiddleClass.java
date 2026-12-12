import com.google.errorprone.annotations.Immutable;

@Immutable(containerOf = "M")
public class MiddleClass<M> extends SuperMostType<M> {
  // Empty
}
