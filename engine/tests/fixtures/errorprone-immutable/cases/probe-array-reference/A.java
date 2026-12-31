import com.google.errorprone.annotations.Immutable;
import java.util.List;

class A {
  @Immutable
  interface Marked {}

  String[] names(List<String> names) {
    return names.stream().toArray(String[]::new);
  }
}
