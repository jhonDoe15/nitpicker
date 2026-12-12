package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K101(@c.NonNull String a) { void m() { if (this.a == null) {} } }
