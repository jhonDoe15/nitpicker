package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K57(String a) { public String a() { return a; } void m() { if (a() == null) {} } }
