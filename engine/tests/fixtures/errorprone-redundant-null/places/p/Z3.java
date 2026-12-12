package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class Z3 { void f(String x) { record R(@Nullable String x) { boolean g() { return x == null; } } } }
