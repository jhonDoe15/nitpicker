package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K43(@Nullable String a) { void m() { if (this.a == null) {} } }
