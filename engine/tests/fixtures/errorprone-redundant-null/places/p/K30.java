package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K30 { void m(R30 r) { if (r.a() == null) {} } }
record R30(@n.NonNull String a) {}
