package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K20 { void m(R20 r) { if (r.a() == null) {} } }
record R20(@r.NonNull String a) {}
