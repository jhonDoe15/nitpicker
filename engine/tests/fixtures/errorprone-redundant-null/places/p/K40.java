package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K40 { void m(R40 r) { if (r.a() == null) {} } }
record R40(@b.Nullable String a) {}
