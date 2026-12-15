package shop.scope;

/** Its setter gives null on a test other than a null check, so null may not clear it: current is reported. */
public class Currency {
    private static final ThreadLocal<String> current = new ThreadLocal<>();

    public static void setCurrent(String code) {
        current.set(code.isEmpty() ? null : code);
    }
}
