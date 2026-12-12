import java.lang.annotation.Annotation;

final class MyTest implements Test {
  // BUG: Diagnostic contains: non-final field 'xs'
  public Object[] xs = {};

  public Class<? extends Annotation> annotationType() {
    return null;
  }
}
