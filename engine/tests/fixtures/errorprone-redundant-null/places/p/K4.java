package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K4(String a) { void m() { if (a() == null) {} } }
