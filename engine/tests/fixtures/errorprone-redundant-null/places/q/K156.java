package q;
import org.jspecify.annotations.Nullable;
import org.jspecify.annotations.NonNull;
class K156 { @Nullable String pick(Object a) { return null; } String pick(String a) { return ""; } void m(Object o) { if (pick(o) == null) {} if (pick("") == null) {} if (pick((Object) null) == null) {} } }
