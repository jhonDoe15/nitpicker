package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K15 { void m(R15 r) { if (r.a() == null) {} } }
record R15(@f.NonNull String a) {}
