package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K5 { void m(R5 r) { if (r.a() == null) {} } }
record R5(String a) {}
