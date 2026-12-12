package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
record P146(String x, Object y) {} class K146 { void m(Object o) { if (o instanceof P146(String x, var y) && x == null && y == null) {} } }
