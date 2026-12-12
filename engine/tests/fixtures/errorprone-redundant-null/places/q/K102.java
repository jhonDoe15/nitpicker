package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K102(@c.NonNull String a) { void m() { if (a() == null) {} } }
