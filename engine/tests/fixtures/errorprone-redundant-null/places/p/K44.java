package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K44(@Nullable String a) { void m() { if (a() == null) {} } }
