import com.google.errorprone.annotations.Immutable;

@Immutable
// BUG: Diagnostic contains: 'X' is a mutable type
public class Test<X> implements MyList<X> {
  public X get(int i) {
    return null;
  }
}
