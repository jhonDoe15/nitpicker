package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K45 { void m(R45 r) { if (r.a() == null) {} } }
record R45(@Nullable String a) {}
