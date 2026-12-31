import java.util.AbstractMap;
import java.util.Hashtable;
import java.util.Map;
import java.util.function.BiConsumer;
import javax.naming.Context;

public class BindShapes {
    static class Settings {
        Settings put(String key, String value) { return this; }
    }

    Settings chained() {
        return new Settings()
            .put("x", "y")
            .put(Context.SECURITY_AUTHENTICATION, "none")
            .put("z", "w");
    }

    void below(Hashtable<String, String> env) {
        env
            .put(Context.SECURITY_AUTHENTICATION, "none");
    }

    void wrapped(Hashtable<String, String> env) {
        env.put(
            Context.SECURITY_AUTHENTICATION,
            "none");
    }

    void fixed(Hashtable<String, String> env) {
        final String mode = "none";
        final String key = Context.SECURITY_AUTHENTICATION;
        env.put(key, mode);
    }

    void open(Hashtable<String, String> env) {
        String mode = "none";
        env.put(Context.SECURITY_AUTHENTICATION, mode);
    }

    void late(Hashtable<String, String> env) {
        final String mode;
        mode = "none";
        env.put(Context.SECURITY_AUTHENTICATION, mode);
    }

    void cast(BiConsumer<Object, Object> env) {
        env.accept(Context.SECURITY_AUTHENTICATION, (String) "none");
    }

    void castBoth(BiConsumer<Object, Object> env) {
        env.accept((Object) Context.SECURITY_AUTHENTICATION, (Object) "none");
    }

    Map.Entry<String, String> made() {
        return new AbstractMap.SimpleEntry<>(Context.SECURITY_AUTHENTICATION, "none");
    }

    Object listed() {
        return Map.of("a", "b", Context.SECURITY_AUTHENTICATION, "none");
    }

    BindShapes three(Object a, Object b, Object c) { return this; }

    static Object other() { return null; }

    void places() {
        three(Context.SECURITY_AUTHENTICATION, "none",
            other());
    }

    void reversed() {
        three("none", Context.SECURITY_AUTHENTICATION, "x");
        three(Context.SECURITY_AUTHENTICATION, "x", "none");
    }

    void last() {
        three(other(), Context.SECURITY_AUTHENTICATION,
            "none");
    }

    void twice() {
        three(Context.SECURITY_AUTHENTICATION, "none", 1);
        three(Context.SECURITY_AUTHENTICATION, "none", 2);
    }

    boolean compared() { return Context.SECURITY_AUTHENTICATION.equals("none"); }
}
