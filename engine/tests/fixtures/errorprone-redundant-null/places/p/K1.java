package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
public record K1(String a) { public K1 { if (a == null) {} } }
