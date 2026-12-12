package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C4 {
  void m(@NonNull String[] a) { if (a == null) {} }
}
