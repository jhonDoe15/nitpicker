package shop.scope;

/** Two one-parameter setters share a name, so a call cannot be told apart by name: notch is reported. */
public class Shed {
    private static final ThreadLocal<String> notch = new ThreadLocal<>();

    public static void nick(String code) {
        notch.set(code);
    }

    public static void nick(Integer number) {
        notch.set(String.valueOf(number));
    }
}
