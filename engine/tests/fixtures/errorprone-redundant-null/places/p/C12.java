package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C12 {
  void m(String @NonNull [] @Nullable [] a) { if (a == null) {} }
}
