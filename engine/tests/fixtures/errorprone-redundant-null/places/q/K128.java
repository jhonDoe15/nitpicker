package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K128 { void m(R128 r) { if (r.a() == null) {} } }
record R128(@d.Nullable String a) {}
