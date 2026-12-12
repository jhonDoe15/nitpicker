package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K35 { void m(R35 r) { if (r.a() == null) {} } }
record R35(@NonNull String a) {}
