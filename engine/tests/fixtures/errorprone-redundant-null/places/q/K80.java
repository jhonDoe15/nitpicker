package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K80(String a) { void m() { if (a == null) {} } }
