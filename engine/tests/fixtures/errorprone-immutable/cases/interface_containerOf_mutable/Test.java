import com.google.errorprone.annotations.Immutable;

@Immutable
public class Test<X> {
  // BUG: Diagnostic contains: mutable type for 'T'
  private final MyList<X> l = null;
}
