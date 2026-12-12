package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K144 { void m(Object o) { switch (o) { case String s when s == null -> {} case Integer s -> { if (s == null) {} } default -> {} } } }
