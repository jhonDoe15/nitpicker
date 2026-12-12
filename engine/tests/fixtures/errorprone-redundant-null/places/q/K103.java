package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K103 { void m(R103 r) { if (r.a() == null) {} } }
record R103(@c.NonNull String a) {}
