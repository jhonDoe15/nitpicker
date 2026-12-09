package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K98 { void m(R98 r) { if (r.a() == null) {} } }
record R98(@r.NonNull String a) {}
