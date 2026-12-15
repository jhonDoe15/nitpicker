package shop.scope;

import java.util.function.Supplier;

/** Its setter keeps null as null, and Pricing calls it with null in a finally block: current is not reported. */
public class Lookup {
    private static final ThreadLocal<Supplier<String>> current = new ThreadLocal<>();

    public static Supplier<String> current() {
        return current.get();
    }

    public static void setCurrent(Supplier<String> supplier) {
        current.set(supplier != null ? cached(supplier) : null);
    }

    private static Supplier<String> cached(Supplier<String> supplier) {
        String value = supplier.get();
        return () -> value;
    }
}
