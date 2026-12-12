package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C11 {
  void m(String @Nullable [] @NonNull [] a) { if (a == null) {} }
}
