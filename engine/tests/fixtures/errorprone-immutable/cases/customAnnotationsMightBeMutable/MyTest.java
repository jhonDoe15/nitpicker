import com.google.errorprone.annotations.Immutable;
import java.lang.annotation.Annotation;

@Immutable
final class MyTest implements Test {
  // BUG: Diagnostic contains: non-final
  public Object[] xs = {};

  public Class<? extends Annotation> annotationType() {
    return null;
  }
}
