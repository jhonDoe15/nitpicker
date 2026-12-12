package p;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class Z2 { @Nullable String s; boolean f(Object o) { return o instanceof String s && new Object() { boolean g() { return s == null; } }.g(); } }
