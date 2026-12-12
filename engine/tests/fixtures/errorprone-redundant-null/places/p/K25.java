package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K25 { void m(R25 r) { if (r.a() == null) {} } }
record R25(@c.NonNull String a) {}
