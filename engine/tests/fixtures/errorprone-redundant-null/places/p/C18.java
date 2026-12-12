package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C18 {
  void m(String @Nullable ... a) { if (a == null) {} }
}
