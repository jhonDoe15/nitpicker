package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K12(@f.NonNull String a) { void m() { if (a == null) {} } }
