package shop.scope;

/** Harvest restores a saved value through its setter in finally, never null, so nothing clears it: steward is reported. */
public class Plot {
    private static final ThreadLocal<String> steward = new ThreadLocal<>();

    public static String steward() {
        return steward.get();
    }

    public static void deed(String name) {
        steward.set(name == null ? null : name.trim());
    }
}
