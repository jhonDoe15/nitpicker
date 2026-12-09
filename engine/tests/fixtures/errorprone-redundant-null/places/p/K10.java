package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K10 { void m(R10 r) { if (r.a() == null) {} } }
record R10(@d.NonNull String a) {}
