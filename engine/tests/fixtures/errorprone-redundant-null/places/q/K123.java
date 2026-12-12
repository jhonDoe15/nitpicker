package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K123 { void m(R123 r) { if (r.a() == null) {} } }
record R123(@Nullable String a) {}
