package shop.scope;

/** Billing restores a saved value through its setter in finally, never null, so nothing clears it: reported. */
public class Tenant {
    private static final ThreadLocal<String> current = new ThreadLocal<>();

    public static String current() {
        return current.get();
    }

    public static void setCurrent(String id) {
        current.set(id == null ? null : id.trim());
    }
}
