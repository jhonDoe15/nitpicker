package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class Z20 { void m() { try { if (true) throw new java.io.IOException(); } catch (java.io.@NonNull IOException | RuntimeException x) { if (x == null) {} } } }
