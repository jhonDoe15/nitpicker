package shop.scope;

/** Its setter keeps null as null, and Billing restores the previous value through it in finally: not reported. */
public class Tenant {
    private static final ThreadLocal<String> current = new ThreadLocal<>();

    public static String current() {
        return current.get();
    }

    public static void setCurrent(String id) {
        current.set(id == null ? null : id.trim());
    }
}
