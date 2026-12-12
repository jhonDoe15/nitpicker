package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C13 {
  void m(@NonNull String @Nullable [] a) { if (a == null) {} }
}
