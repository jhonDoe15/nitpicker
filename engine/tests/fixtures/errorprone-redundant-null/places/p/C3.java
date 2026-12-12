package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C3 {
  void m(@Nullable String[] a) { if (a == null) {} }
}
