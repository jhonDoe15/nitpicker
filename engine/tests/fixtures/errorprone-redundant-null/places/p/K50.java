package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K50 { void m(R50 r) { if (r.a() == null) {} } }
record R50(@d.Nullable String a) {}
