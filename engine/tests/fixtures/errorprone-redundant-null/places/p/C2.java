package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C2 {
  void m(String @NonNull [] a) { if (a == null) {} }
}
