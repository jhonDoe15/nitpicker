package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
enum Z16 { @d.NonNull @Nullable A, B; boolean f() { return A == null; } }
