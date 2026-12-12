import com.google.errorprone.annotations.Immutable;
import javax.lang.model.element.ElementKind;

@Immutable
class Test {
  private final ElementKind ek = null;
}
