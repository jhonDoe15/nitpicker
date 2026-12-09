package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
record P68(String x, Object y) {} class K68 { void m(Object o) { if (o instanceof P68(String x, var y) && x == null && y == null) {} } }
