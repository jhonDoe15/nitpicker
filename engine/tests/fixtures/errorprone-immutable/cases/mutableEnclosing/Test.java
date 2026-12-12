import com.google.errorprone.annotations.Immutable;

public class Test {
  int x = 0;

  @Immutable
  // BUG: Diagnostic contains: 'Inner' has mutable enclosing instance 'Test'
  public class Inner {
    public int count() {
      return x++;
    }
  }
}
