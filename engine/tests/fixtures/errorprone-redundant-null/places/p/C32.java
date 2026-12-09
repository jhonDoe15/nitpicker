package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public class C32 {
  String @Nullable [] f() { return null; } void m() { if (f() == null) {} }
}
