package shop.scope;

/** Two one-parameter setters share a name, so a call cannot be told apart by name: current is reported. */
public class Region {
    private static final ThreadLocal<String> current = new ThreadLocal<>();

    public static void setCurrent(String code) {
        current.set(code);
    }

    public static void setCurrent(Integer number) {
        current.set(String.valueOf(number));
    }
}
