package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K27(@n.NonNull String a) { void m() { if (a == null) {} } }
