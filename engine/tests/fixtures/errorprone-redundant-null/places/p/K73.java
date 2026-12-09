package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K73 { static class B { String p; } void m(String p) { new B() { void n() { if (p == null) {} } }; } }
